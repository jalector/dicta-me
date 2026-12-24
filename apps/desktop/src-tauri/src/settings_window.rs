//! Ventana de ajustes e historial (RF-07, RF-09). Ver ADR 0023.
//!
//! Se crea al abrirla y se destruye al cerrarla, así que en reposo no gasta memoria
//! (RNF-05). Cerrarla no cierra la app: la ventana oculta de la píldora la mantiene
//! viva.

use std::sync::{Mutex, PoisonError};
use std::thread;

use serde::Serialize;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::events::emit_logged;
use crate::state::{AppState, AppStatus};

/// Etiqueta de la ventana. La interfaz elige qué dibujar con ella.
pub const SETTINGS_LABEL: &str = "settings";
/// La ventana ya estaba abierta y debe cambiar de pestaña. Payload: [`OpenTabPayload`].
pub const OPEN_TAB: &str = "settings:open-tab";

const TITLE: &str = "dicta-me";
/// Tamaños en px lógicos.
const SIZE: (f64, f64) = (720.0, 560.0);
const MIN_SIZE: (f64, f64) = (600.0, 440.0);

/// Pestaña que se puede abrir desde fuera de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsTab {
    General,
    History,
}

impl SettingsTab {
    /// Página de una ventana nueva, con su pestaña inicial.
    fn page(self) -> &'static str {
        match self {
            Self::General => "index.html?tab=general",
            Self::History => "index.html?tab=history",
        }
    }
}

/// Payload de [`OPEN_TAB`], por ejemplo `{ "tab": "history" }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OpenTabPayload {
    pub tab: SettingsTab,
}

/// Abre la ventana, o la enfoca si ya está abierta. Con `None`, una ventana abierta
/// no cambia de pestaña y una nueva empieza en General.
///
/// No bloquea, así que sirve desde el hilo principal. En Windows, crear una ventana
/// dentro de un evento del menú o de un comando síncrono congela la app: por eso
/// todo ocurre en un hilo aparte.
pub fn open(app: &AppHandle, tab: Option<SettingsTab>) {
    if app.state::<AppState>().status() == AppStatus::Quitting {
        return;
    }
    let app = app.clone();
    let spawned = thread::Builder::new()
        .name("dicta-ventana".into())
        .spawn(move || {
            if let Err(e) = show_or_create(&app, tab) {
                eprintln!("dicta-me: no se pudo abrir la ventana de ajustes. {e}");
            }
        });
    if let Err(e) = spawned {
        eprintln!("dicta-me: no se pudo crear el hilo de la ventana. {e}");
    }
}

fn show_or_create(app: &AppHandle, tab: Option<SettingsTab>) -> tauri::Result<()> {
    // Dos clics seguidos no crean la ventana dos veces: el segundo la encuentra hecha.
    static OPENING: Mutex<()> = Mutex::new(());
    let _opening = OPENING.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        if let Some(tab) = tab {
            emit_logged(app, OPEN_TAB, OpenTabPayload { tab });
        }
        window.unminimize()?;
        return show(&window);
    }

    let page = tab.unwrap_or(SettingsTab::General).page();
    WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App(page.into()))
        .title(TITLE)
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
        .center()
        // Se muestra con la página cargada, para que no se vea un destello blanco.
        .visible(false)
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished
                && let Err(e) = show(&window)
            {
                eprintln!("dicta-me: no se pudo mostrar la ventana de ajustes. {e}");
            }
        })
        .build()?;
    Ok(())
}

fn show(window: &WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    window.set_focus()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf07_maps_tabs_to_page_and_payload() {
        let rows = [
            (
                SettingsTab::General,
                "index.html?tab=general",
                r#"{"tab":"general"}"#,
            ),
            (
                SettingsTab::History,
                "index.html?tab=history",
                r#"{"tab":"history"}"#,
            ),
        ];

        for (tab, page, payload) in rows {
            assert_eq!(tab.page(), page);
            assert_eq!(
                serde_json::to_string(&OpenTabPayload { tab }).expect("payload serializable"),
                payload
            );
        }
    }
}
