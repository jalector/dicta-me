//! Prueba de micrófono del primer arranque (RF-08). Ver ADR 0018 y ADR 0025.
//!
//! El micrófono solo está abierto durante la prueba, y de él solo sale el nivel: el
//! audio no se guarda ni en memoria (RNF-03).

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use dicta_adapters::audio::LevelMonitor;
use tauri::{AppHandle, Manager};

use crate::events::level_emitter;
use crate::welcome_window::WELCOME_LABEL;

/// Nivel del micrófono, 20 veces por segundo durante la prueba. Payload:
/// [`LevelPayload`](crate::events::LevelPayload). No es `audio:level`, para que la
/// prueba no mueva la onda de la píldora.
pub const MICROPHONE_LEVEL: &str = "microphone:level";

/// La prueba en curso. Vive en el estado administrado de Tauri.
#[derive(Default)]
pub struct MicTest(Mutex<Option<LevelMonitor>>);

impl MicTest {
    fn monitor(&self) -> MutexGuard<'_, Option<LevelMonitor>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Abre el micrófono y emite su nivel. Sustituye a la prueba anterior. `None` es el
/// micrófono predeterminado del sistema.
///
/// El detalle de un error solo sale en stderr.
#[tauri::command(async)]
pub fn start_mic_test(app: AppHandle, microphone: Option<String>) -> Result<(), ()> {
    let mic_test = app.state::<MicTest>();
    let mut current = mic_test.monitor();
    // Cierra el anterior antes de abrir otro: puede ser el mismo.
    *current = None;
    let monitor = LevelMonitor::start(microphone, level_emitter(app.clone(), MICROPHONE_LEVEL))
        .map_err(|e| eprintln!("dicta-me: {e}"))?;
    // La ventana se pudo cerrar mientras el micrófono abría: ya nadie lo soltaría.
    if app.get_webview_window(WELCOME_LABEL).is_some() {
        *current = Some(monitor);
    }
    Ok(())
}

/// Cierra el micrófono de la prueba.
#[tauri::command(async)]
pub fn stop_mic_test(app: AppHandle) {
    *app.state::<MicTest>().monitor() = None;
}

/// Cierra el micrófono cuando se destruye la ventana, porque React no alcanza a avisar.
///
/// Usa un hilo aparte: el principal no espera a un micrófono que todavía está abriendo.
pub fn release(app: &AppHandle) {
    let app = app.clone();
    let spawned = thread::Builder::new()
        .name("dicta-prueba".into())
        .spawn(move || stop_mic_test(app));
    if let Err(e) = spawned {
        eprintln!("dicta-me: no se pudo cerrar la prueba de micrófono. {e}");
    }
}
