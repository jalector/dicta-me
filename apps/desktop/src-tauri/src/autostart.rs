//! Comandos del inicio con Windows (RF-07). Ver ADR 0031.
//!
//! El valor vive solo en Windows, y no en `settings.json`: la persona también puede
//! cambiarlo en el Administrador de tareas. Cambiarlo no reinicia la sesión de dictado.

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

/// Indica si Windows abre dicta-me al iniciar la sesión de la persona.
///
/// `async` lo saca del hilo principal: lee el registro. El detalle de un error solo sale
/// en stderr; la interfaz muestra su propio texto.
#[tauri::command(async)]
pub fn get_autostart(app: AppHandle) -> Result<bool, ()> {
    app.autolaunch().is_enabled().map_err(|e| report(&e))
}

/// Activa o quita el inicio con Windows y devuelve lo que quedó. Si Windows no aplicó el
/// cambio, es un error aunque no haya dado ninguno.
#[tauri::command(async)]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, ()> {
    let autostart = app.autolaunch();
    let changed = if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    };
    changed.map_err(|e| report(&e))?;

    let applied = autostart.is_enabled().map_err(|e| report(&e))?;
    if applied != enabled {
        report(&"Windows no aplicó el cambio");
        return Err(());
    }
    Ok(applied)
}

fn report(error: &dyn std::fmt::Display) {
    eprintln!("dicta-me: no se pudo leer o cambiar el inicio con Windows. {error}");
}
