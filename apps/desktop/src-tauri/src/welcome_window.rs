//! Ventana de primer arranque (RF-08). Ver ADR 0025.
//!
//! Se abre cuando la app se queda sin dictado porque falta el modelo. Eso se sabe
//! mirando el disco, así que no se guarda si la persona ya la vio.

use tauri::{AppHandle, Manager};

use crate::window::AppWindow;

pub const WELCOME_LABEL: &str = "welcome";

static WINDOW: AppWindow = AppWindow {
    label: WELCOME_LABEL,
    size: (600.0, 540.0),
    min_size: (600.0, 540.0),
};

/// Abre la ventana, o la enfoca si ya está abierta.
pub fn open(app: &AppHandle) {
    WINDOW.open(app, "index.html", |_| {});
}

/// Cierra la ventana. Una descarga en curso sigue en segundo plano.
#[tauri::command(async)]
pub fn close_welcome(app: AppHandle) {
    if let Some(window) = app.get_webview_window(WELCOME_LABEL)
        && let Err(e) = window.close()
    {
        eprintln!("dicta-me: no se pudo cerrar la ventana {WELCOME_LABEL}. {e}");
    }
}
