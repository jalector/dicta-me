//! Icono en la bandeja del sistema (RF-06): menú, icono gris, pausa y salida
//! ordenada. Ver ADR 0020.
//!
//! La bandeja vive en Rust y llama directo a la sesión, así que funciona aunque la
//! ventana web no haya cargado.

use std::error::Error;
use std::sync::{PoisonError, TryLockError};
use std::thread;

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};

use crate::downloads::Downloads;
use crate::settings_window::{self, SettingsTab};
use crate::state::{AppState, AppStatus, StartFailure};

const TRAY_ID: &str = "dicta-me";
const TOGGLE_ID: &str = "toggle";
const HISTORY_ID: &str = "history";
const SETTINGS_ID: &str = "settings";
const QUIT_ID: &str = "quit";

/// Lo que muestra la bandeja en cada `AppStatus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    /// Texto al pasar el ratón.
    pub tooltip: String,
    /// Pausar o Activar.
    pub toggle_label: &'static str,
    pub toggle_enabled: bool,
    /// Historial, Ajustes y Salir.
    pub actions_enabled: bool,
    pub gray_icon: bool,
}

/// Vista de la bandeja para `status`. `download` es el porcentaje de la descarga en
/// curso.
pub fn tray_view(status: AppStatus, download: Option<u8>) -> TrayView {
    let (tooltip, toggle_label, toggle_enabled, gray_icon) = match status {
        AppStatus::Starting => ("dicta-me: iniciando…", "Pausar", false, true),
        AppStatus::Ready => ("dicta-me: listo para dictar", "Pausar", true, false),
        AppStatus::Busy => ("dicta-me: dictando", "Pausar", false, false),
        AppStatus::Paused => ("dicta-me: en pausa", "Activar", true, true),
        AppStatus::Unavailable(StartFailure::ModelMissing) => (
            "dicta-me: sin dictado. Falta el modelo de voz",
            "Pausar",
            false,
            true,
        ),
        AppStatus::Unavailable(StartFailure::UnsupportedCpu) => (
            "dicta-me: sin dictado. Este procesador no es compatible",
            "Pausar",
            false,
            true,
        ),
        AppStatus::Unavailable(StartFailure::Hotkey) => (
            "dicta-me: sin dictado. El atajo no está disponible",
            "Pausar",
            false,
            true,
        ),
        AppStatus::Unavailable(StartFailure::Other) => (
            "dicta-me: sin dictado. No se pudo iniciar",
            "Pausar",
            false,
            true,
        ),
        AppStatus::Quitting => ("dicta-me: cerrando…", "Pausar", false, false),
    };
    // Los demás estados duran poco o dicen algo más importante que la descarga.
    let tooltip = match (status, download) {
        (AppStatus::Unavailable(StartFailure::ModelMissing), Some(percent)) => {
            format!("dicta-me: descargando el modelo ({percent} %)")
        }
        (AppStatus::Ready, Some(percent)) => {
            format!("{tooltip}. Descargando un modelo ({percent} %)")
        }
        _ => tooltip.to_owned(),
    };
    TrayView {
        tooltip,
        toggle_label,
        toggle_enabled,
        actions_enabled: status != AppStatus::Quitting,
        gray_icon,
    }
}

/// Convierte una imagen RGBA a escala de grises con la luminancia de cada píxel.
/// Conserva la transparencia.
pub fn to_gray(rgba: &[u8]) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|&[r, g, b, alpha]| {
            let [r, g, b] = [r, g, b].map(u32::from);
            // Los pesos suman 1000, así que el resultado cabe en un byte.
            let luma = u8::try_from((299 * r + 587 * g + 114 * b + 500) / 1000).unwrap_or(u8::MAX);
            [luma, luma, luma, alpha]
        })
        .collect()
}

/// Piezas de la bandeja que cambian con el estado. Vive en el estado administrado de
/// Tauri.
struct Tray {
    icon: TrayIcon<Wry>,
    toggle: MenuItem<Wry>,
    history: MenuItem<Wry>,
    settings: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    color: Image<'static>,
    gray: Image<'static>,
}

/// Crea el icono de la bandeja con el estado actual. Corre en `setup`, en el hilo
/// principal.
pub fn create(app: &AppHandle) -> Result<(), Box<dyn Error>> {
    let color = app
        .default_window_icon()
        .ok_or("la app no tiene icono para la bandeja")?
        .clone()
        .to_owned();
    let gray = Image::new_owned(to_gray(color.rgba()), color.width(), color.height());
    let view = current_view(app);

    let toggle = MenuItem::with_id(
        app,
        TOGGLE_ID,
        view.toggle_label,
        view.toggle_enabled,
        None::<&str>,
    )?;
    let history = MenuItem::with_id(
        app,
        HISTORY_ID,
        "Historial",
        view.actions_enabled,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(
        app,
        SETTINGS_ID,
        "Ajustes",
        view.actions_enabled,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, QUIT_ID, "Salir", view.actions_enabled, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &history, &settings, &separator, &quit])?;

    let initial_icon = if view.gray_icon { &gray } else { &color };
    let icon = TrayIconBuilder::with_id(TRAY_ID)
        .icon(initial_icon.clone())
        .tooltip(view.tooltip)
        .menu(&menu)
        // El menú se abre con clic izquierdo o derecho.
        .show_menu_on_left_click(true)
        .on_menu_event(on_menu_event)
        .build(app)?;

    app.manage(Tray {
        icon,
        toggle,
        history,
        settings,
        quit,
        color,
        gray,
    });
    Ok(())
}

/// Pide al hilo principal que muestre el estado actual en la bandeja. No bloquea, así
/// que sirve desde cualquier hilo.
///
/// El hilo principal lee el estado al aplicar el cambio: si dos hilos piden cambios
/// casi a la vez, la bandeja queda con el último estado.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        if let Err(e) = show(&handle) {
            eprintln!("dicta-me: no se pudo actualizar la bandeja. {e}");
        }
    });
    if let Err(e) = queued {
        eprintln!("dicta-me: no se pudo actualizar la bandeja. {e}");
    }
}

fn current_view(app: &AppHandle) -> TrayView {
    tray_view(
        app.state::<AppState>().status(),
        app.state::<Downloads>().percent(),
    )
}

/// Aplica la vista del estado actual. Corre en el hilo principal.
fn show(app: &AppHandle) -> tauri::Result<()> {
    let Some(tray) = app.try_state::<Tray>() else {
        return Ok(());
    };
    let view = current_view(app);
    let icon = if view.gray_icon {
        &tray.gray
    } else {
        &tray.color
    };
    tray.icon.set_icon(Some(icon.clone()))?;
    tray.icon.set_tooltip(Some(view.tooltip))?;
    tray.toggle.set_text(view.toggle_label)?;
    tray.toggle.set_enabled(view.toggle_enabled)?;
    tray.history.set_enabled(view.actions_enabled)?;
    tray.settings.set_enabled(view.actions_enabled)?;
    tray.quit.set_enabled(view.actions_enabled)
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        TOGGLE_ID => toggle_pause(app),
        HISTORY_ID => settings_window::open(app, Some(SettingsTab::History)),
        SETTINGS_ID => settings_window::open(app, Some(SettingsTab::General)),
        QUIT_ID => quit(app),
        _ => {}
    }
}

/// Pausa o reanuda la sesión (RF-06). La opción del menú cambia cuando la sesión
/// avisa `Paused` o `Idle`, no aquí.
///
/// Corre en el hilo principal, que nunca espera el candado de la sesión: si otro hilo
/// la está arrancando, reiniciando o cerrando, el clic se ignora.
fn toggle_pause(app: &AppHandle) {
    let state = app.state::<AppState>();
    let runtime = match state.runtime().try_lock() {
        Ok(runtime) => runtime,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    let Some(session) = runtime.session.as_ref() else {
        return;
    };
    match state.status() {
        AppStatus::Ready => session.pause(),
        AppStatus::Paused => session.resume(),
        _ => {}
    }
}

/// Salida ordenada (RNF-08): pasa a `Quitting` y suelta la sesión en el hilo
/// `dicta-salida`, que cierra la app al terminar.
fn quit(app: &AppHandle) {
    if !app.state::<AppState>().begin_quit() {
        return;
    }
    refresh(app);

    let handle = app.clone();
    let spawned = thread::Builder::new()
        .name("dicta-salida".into())
        .spawn(move || {
            let state = handle.state::<AppState>();
            // Espera al hilo que esté arrancando o reiniciando la sesión.
            let session = state
                .runtime()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .session
                .take();
            // Soltar la sesión descarta una grabación en curso y espera a que termine
            // la transcripción, con su historial y su pegado.
            drop(session);
            handle.exit(0);
        });
    if let Err(e) = spawned {
        eprintln!("dicta-me: no se pudo crear el hilo de salida. {e}");
        app.exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(
        tooltip: &str,
        toggle_label: &'static str,
        toggle_enabled: bool,
        actions_enabled: bool,
        gray_icon: bool,
    ) -> TrayView {
        TrayView {
            tooltip: tooltip.to_owned(),
            toggle_label,
            toggle_enabled,
            actions_enabled,
            gray_icon,
        }
    }

    #[test]
    fn rf06_tray_view_for_every_status() {
        let rows = [
            (
                AppStatus::Starting,
                view("dicta-me: iniciando…", "Pausar", false, true, true),
            ),
            (
                AppStatus::Ready,
                view("dicta-me: listo para dictar", "Pausar", true, true, false),
            ),
            (
                AppStatus::Busy,
                view("dicta-me: dictando", "Pausar", false, true, false),
            ),
            (
                AppStatus::Paused,
                view("dicta-me: en pausa", "Activar", true, true, true),
            ),
            (
                AppStatus::Unavailable(StartFailure::ModelMissing),
                view(
                    "dicta-me: sin dictado. Falta el modelo de voz",
                    "Pausar",
                    false,
                    true,
                    true,
                ),
            ),
            (
                AppStatus::Unavailable(StartFailure::UnsupportedCpu),
                view(
                    "dicta-me: sin dictado. Este procesador no es compatible",
                    "Pausar",
                    false,
                    true,
                    true,
                ),
            ),
            (
                AppStatus::Unavailable(StartFailure::Hotkey),
                view(
                    "dicta-me: sin dictado. El atajo no está disponible",
                    "Pausar",
                    false,
                    true,
                    true,
                ),
            ),
            (
                AppStatus::Unavailable(StartFailure::Other),
                view(
                    "dicta-me: sin dictado. No se pudo iniciar",
                    "Pausar",
                    false,
                    true,
                    true,
                ),
            ),
            (
                AppStatus::Quitting,
                view("dicta-me: cerrando…", "Pausar", false, false, false),
            ),
        ];

        for (status, expected) in rows {
            assert_eq!(tray_view(status, None), expected, "{status:?}");

            // Con una descarga en curso solo cambia el texto, y solo en dos estados.
            let tooltip = match status {
                AppStatus::Unavailable(StartFailure::ModelMissing) => {
                    "dicta-me: descargando el modelo (42 %)".to_owned()
                }
                AppStatus::Ready => {
                    "dicta-me: listo para dictar. Descargando un modelo (42 %)".to_owned()
                }
                _ => expected.tooltip.clone(),
            };
            assert_eq!(
                tray_view(status, Some(42)),
                TrayView {
                    tooltip,
                    ..expected
                },
                "{status:?}"
            );
        }
    }

    #[test]
    fn rf06_gray_icon_keeps_transparency() {
        let rgba = [
            255, 0, 0, 255, // rojo opaco
            0, 255, 0, 128, // verde semitransparente
            0, 0, 255, 0, // azul transparente
            10, 20, 30, 64,
        ];

        let gray = to_gray(&rgba);

        assert_eq!(gray.len(), rgba.len());
        for (&[r, g, b, alpha], original) in
            gray.as_chunks::<4>().0.iter().zip(rgba.as_chunks::<4>().0)
        {
            assert!(r == g && g == b, "gris: {:?}", [r, g, b]);
            assert_eq!(alpha, original[3], "transparencia de {original:?}");
        }
        // Luminancia: 0.299 R + 0.587 G + 0.114 B.
        assert_eq!(
            &gray[..12],
            &[76, 76, 76, 255, 150, 150, 150, 128, 29, 29, 29, 0]
        );
    }
}
