//! Ventanas con marco de la app: la de ajustes y la de primer arranque. Ver ADR 0023 y
//! ADR 0025.
//!
//! Se crean al abrirlas y se destruyen al cerrarlas, así que en reposo no gastan
//! memoria (RNF-05). Cerrarlas no cierra la app: la ventana oculta de la píldora la
//! mantiene viva.

use std::sync::{Mutex, PoisonError};
use std::thread;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::state::{AppState, AppStatus};

const TITLE: &str = "dicta-me";

/// Una ventana que se puede abrir. Los tamaños van en px lógicos.
pub struct AppWindow {
    /// Etiqueta de la ventana. La interfaz elige qué dibujar con ella.
    pub label: &'static str,
    pub size: (f64, f64),
    pub min_size: (f64, f64),
}

impl AppWindow {
    /// Abre la ventana en `page`. Si ya está abierta, llama a `on_open` y la enfoca. En
    /// `Quitting` no hace nada.
    ///
    /// No bloquea, así que sirve desde el hilo principal. En Windows, crear una ventana
    /// dentro de un evento del menú o de un comando síncrono congela la app: por eso
    /// todo ocurre en un hilo aparte.
    pub fn open(
        &'static self,
        app: &AppHandle,
        page: &'static str,
        on_open: impl FnOnce(&AppHandle) + Send + 'static,
    ) {
        if app.state::<AppState>().status() == AppStatus::Quitting {
            return;
        }
        let app = app.clone();
        let spawned = thread::Builder::new()
            .name("dicta-ventana".into())
            .spawn(move || {
                if let Err(e) = self.show_or_create(&app, page, on_open) {
                    eprintln!("dicta-me: no se pudo abrir la ventana {}. {e}", self.label);
                }
            });
        if let Err(e) = spawned {
            eprintln!("dicta-me: no se pudo crear el hilo de la ventana. {e}");
        }
    }

    fn show_or_create(
        &self,
        app: &AppHandle,
        page: &str,
        on_open: impl FnOnce(&AppHandle),
    ) -> tauri::Result<()> {
        // Dos clics seguidos no crean la ventana dos veces: el segundo la encuentra
        // hecha.
        static OPENING: Mutex<()> = Mutex::new(());
        let _opening = OPENING.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some(window) = app.get_webview_window(self.label) {
            on_open(app);
            window.unminimize()?;
            return show(&window);
        }

        WebviewWindowBuilder::new(app, self.label, WebviewUrl::App(page.into()))
            .title(TITLE)
            .inner_size(self.size.0, self.size.1)
            .min_inner_size(self.min_size.0, self.min_size.1)
            .center()
            // Se muestra con la página cargada, para que no se vea un destello blanco.
            .visible(false)
            .on_page_load(|window, payload| {
                if payload.event() == PageLoadEvent::Finished
                    && let Err(e) = show(&window)
                {
                    eprintln!(
                        "dicta-me: no se pudo mostrar la ventana {}. {e}",
                        window.label()
                    );
                }
            })
            .build()?;
        Ok(())
    }
}

fn show(window: &WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    window.set_focus()
}
