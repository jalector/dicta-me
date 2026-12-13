// Evita que se abra una consola extra en Windows en las compilaciones de release. ¡No borrar!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Raíz de composición de dicta-me: crea los adaptadores, los inyecta en el núcleo
//! y registra los comandos y eventos de Tauri.

mod events;
mod hotkey;

use std::fmt;
use std::fs;
use std::path::PathBuf;

use dicta_adapters::audio::CpalAudioSource;
use dicta_adapters::clipboard::system_inserter;
use dicta_adapters::models::{VAD_MODEL_FILE, model_file, models_dir};
use dicta_adapters::storage::{JsonHistoryRepository, JsonSettingsRepository};
use dicta_adapters::whisper::{WhisperConfig, WhisperTranscriber, default_threads};
use dicta_core::ports::SettingsRepository;
use dicta_core::session::{DictationSession, SessionConfig, SessionPorts};
use tauri::{AppHandle, Manager};

use crate::events::TauriSessionObserver;
use crate::hotkey::TauriHotkeyListener;

/// Devuelve la versión del núcleo; la ventana provisional la muestra.
#[tauri::command]
fn core_version() -> &'static str {
    dicta_core::VERSION
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            // Sin dictado, la app sigue abierta con la ventana provisional. Los avisos
            // visibles llegan con M4.
            match start_dictation(app.handle()) {
                Ok(session) => {
                    app.manage(session);
                }
                Err(e) => eprintln!("dicta-me: {e}"),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core_version])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la app de Tauri");
}

/// Motivo por el que la app sigue sin dictado.
enum StartError {
    /// Falta el modelo de voz o el del VAD en la carpeta `models/`.
    MissingModel(PathBuf),
    /// Falló la carpeta de datos, la carga del modelo o el arranque de la sesión.
    Failed(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingModel(path) => write!(
                f,
                "falta el modelo de voz {}. Descárgalo como indica la sección «Modelos» del README.",
                path.display()
            ),
            Self::Failed(detail) => write!(f, "no se pudo iniciar el dictado. {detail}"),
        }
    }
}

fn failed(error: impl fmt::Display) -> StartError {
    StartError::Failed(error.to_string())
}

/// Crea los adaptadores reales y arranca la sesión de dictado.
///
/// Carga el modelo de voz en el hilo principal: la ventana tarda en aparecer lo que
/// tarda la carga, menos de 1 s con el modelo rápido.
fn start_dictation(app: &AppHandle) -> Result<DictationSession, StartError> {
    let data_dir = app.path().app_data_dir().map_err(failed)?;
    let models = models_dir(&data_dir);
    fs::create_dir_all(&models).map_err(|e| {
        failed(format!(
            "no se pudo crear la carpeta {}: {e}",
            models.display()
        ))
    })?;

    // Aquí solo hacen falta el micrófono y el modelo. La sesión vuelve a leer los
    // ajustes al arrancar.
    let settings_repository = JsonSettingsRepository::new(&data_dir);
    let settings = settings_repository.load().map_err(failed)?;

    let model = models.join(model_file(settings.model));
    let vad_model = models.join(VAD_MODEL_FILE);
    for path in [&model, &vad_model] {
        if !path.is_file() {
            return Err(StartError::MissingModel(path.clone()));
        }
    }

    let transcriber = WhisperTranscriber::new(WhisperConfig {
        model,
        vad_model,
        threads: default_threads(),
    })
    .map_err(failed)?;

    DictationSession::start(
        SessionPorts {
            audio: Box::new(CpalAudioSource::new(settings.microphone)),
            transcriber: Box::new(transcriber),
            inserter: Box::new(system_inserter()),
            hotkeys: Box::new(TauriHotkeyListener::new(app.clone())),
            settings: Box::new(settings_repository),
            history: Box::new(JsonHistoryRepository::new(&data_dir)),
            observer: Box::new(TauriSessionObserver::new(app.clone())),
        },
        SessionConfig::default(),
    )
    .map_err(failed)
}
