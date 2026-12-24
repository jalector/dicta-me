// Evita que se abra una consola extra en Windows en las compilaciones de release. ¡No borrar!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Raíz de composición de dicta-me: crea los adaptadores, los inyecta en el núcleo
//! y registra los comandos y eventos de Tauri.

mod events;
mod history;
mod hotkey;
mod notices;
mod pill;
mod restart;
mod settings;
mod settings_window;
mod state;
mod tray;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::thread;

use dicta_adapters::audio::CpalAudioSource;
use dicta_adapters::clipboard::system_inserter;
use dicta_adapters::models::{VAD_MODEL, models_dir, voice_model};
use dicta_adapters::storage::{JsonHistoryRepository, JsonSettingsRepository};
use dicta_adapters::whisper::{
    SharedTranscriber, WhisperConfig, WhisperTranscriber, default_threads,
};
use dicta_core::error::CoreError;
use dicta_core::model::ModelChoice;
use dicta_core::ports::SettingsRepository;
use dicta_core::session::{DictationSession, SessionConfig, SessionPorts};
use tauri::{AppHandle, Manager};

use crate::events::{TauriSessionObserver, level_emitter};
use crate::hotkey::TauriHotkeyListener;
use crate::notices::Notice;
use crate::settings_window::SettingsTab;
use crate::state::{AppState, AppStatus, LoadedModel, Runtime, StartFailure};

fn main() {
    tauri::Builder::default()
        // Va antes que los demás plugins: la segunda copia se cierra aquí, sin
        // registrar el atajo ni crear otro icono en la bandeja (ADR 0020). El
        // callback corre en la primera copia, en el hilo principal.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            notices::emit_notice(app, Notice::AlreadyRunning);
            settings_window::open(app, None);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(AppState::new())
        .setup(|app| {
            // Tauri ya creó la ventana de la píldora, oculta, desde `tauri.conf.json`.
            pill::ignore_clicks(app.handle())?;
            // La bandeja se crea en `Starting` y responde mientras carga el modelo.
            tray::create(app.handle())?;
            spawn_startup(app.handle().clone())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pill::set_pill_visible,
            notices::startup_notice,
            history::recent_history,
            history::copy_text,
            settings::get_settings,
            settings::set_hotkey,
            settings::set_mode,
            settings::set_microphone,
            settings::set_dictionary,
            settings::list_microphones
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la app de Tauri");
}

/// Arranca el dictado en el hilo `dicta-arranque`, para que la bandeja responda
/// mientras carga el modelo (ADR 0020).
///
/// Sin dictado, la app sigue abierta: la píldora avisa el motivo y la bandeja queda
/// gris con él. Si el atajo está ocupado, abre los ajustes para elegir otro (ADR 0023).
fn spawn_startup(app: AppHandle) -> io::Result<()> {
    thread::Builder::new()
        .name("dicta-arranque".into())
        .spawn(move || {
            let state = app.state::<AppState>();
            // El candado queda tomado hasta terminar el arranque: la salida lo espera.
            let mut runtime = state
                .runtime()
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let failure = launch(&app, &mut runtime, AppStatus::Starting);
            if failure == Some(StartFailure::Hotkey) {
                settings_window::open(&app, Some(SettingsTab::General));
            }
        })?;
    Ok(())
}

/// Arranca la sesión con los ajustes guardados y muestra el resultado en la bandeja.
///
/// `previous` es el estado de la app antes de arrancar: si estaba en pausa, la sesión
/// nueva queda en pausa. Si el arranque falla por un motivo distinto del que ya había,
/// avisa en la píldora y lo devuelve.
///
/// Quien llama tiene el candado de `Runtime` y dejó la app en `Starting`.
fn launch(app: &AppHandle, runtime: &mut Runtime, previous: AppStatus) -> Option<StartFailure> {
    let state = app.state::<AppState>();
    let changed = match start_dictation(app, &mut runtime.model) {
        Ok(session) => {
            if previous == AppStatus::Paused {
                session.pause();
            }
            runtime.session = Some(session);
            state.started()
        }
        Err(e) => {
            // El detalle, como la ruta del modelo, solo sale en stderr.
            eprintln!("dicta-me: {e}");
            state.start_failed(StartFailure::from(&e))
        }
    };
    let status = changed?;
    tray::refresh(app);
    let failure = restart::new_failure(previous, status)?;
    notices::emit_notice(app, Notice::from(failure));
    Some(failure)
}

/// Motivo por el que la app sigue sin dictado.
enum StartError {
    /// Falta el modelo de voz o el del VAD en la carpeta `models/`.
    MissingModel(PathBuf),
    /// No se pudo registrar el atajo, por ejemplo porque otra app lo usa.
    Hotkey(String),
    /// Falló la carpeta de datos, los ajustes, la carga del modelo o el arranque de
    /// la sesión.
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
            Self::Hotkey(detail) | Self::Failed(detail) => {
                write!(f, "no se pudo iniciar el dictado. {detail}")
            }
        }
    }
}

impl From<CoreError> for StartError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::Hotkey(_) => Self::Hotkey(error.to_string()),
            other => failed(other),
        }
    }
}

fn failed(error: impl fmt::Display) -> StartError {
    StartError::Failed(error.to_string())
}

/// Crea los adaptadores reales y arranca la sesión de dictado. Reutiliza el modelo de
/// `loaded` si es el de los ajustes; si no, lo carga y lo deja ahí.
///
/// Nunca corre en el hilo principal: cargar el modelo tarda menos de 1 s con el
/// modelo rápido, pero la bandeja no respondería.
fn start_dictation(
    app: &AppHandle,
    loaded: &mut Option<LoadedModel>,
) -> Result<DictationSession, StartError> {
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

    let transcriber = load_model(&models, settings.model, loaded)?;

    DictationSession::start(
        SessionPorts {
            // El nivel de audio alimenta la onda de la píldora (ADR 0018).
            audio: Box::new(
                CpalAudioSource::new(settings.microphone).with_level(level_emitter(app.clone())),
            ),
            transcriber: Box::new(transcriber),
            inserter: Box::new(system_inserter()),
            hotkeys: Box::new(TauriHotkeyListener::new(app.clone())),
            settings: Box::new(settings_repository),
            history: Box::new(JsonHistoryRepository::new(&data_dir)),
            observer: Box::new(TauriSessionObserver::new(app.clone())),
        },
        SessionConfig::default(),
    )
    // Un atajo que no se pudo registrar se distingue del resto de fallos.
    .map_err(StartError::from)
}

/// Devuelve el modelo de `loaded` si es el elegido. Si no, suelta el anterior antes de
/// cargar el nuevo, para no tener dos en memoria (RNF-05), y lo deja en `loaded`.
///
/// El modelo se conserva aunque después falle el arranque: al elegir otro atajo no se
/// vuelve a cargar.
fn load_model(
    models: &Path,
    choice: ModelChoice,
    loaded: &mut Option<LoadedModel>,
) -> Result<SharedTranscriber, StartError> {
    if let Some(current) = loaded.as_ref().filter(|current| current.choice == choice) {
        return Ok(current.transcriber.clone());
    }
    *loaded = None;

    let model = models.join(voice_model(choice).name);
    let vad_model = models.join(VAD_MODEL.name);
    for path in [&model, &vad_model] {
        if !path.is_file() {
            return Err(StartError::MissingModel(path.clone()));
        }
    }

    let transcriber = SharedTranscriber::from(
        WhisperTranscriber::new(WhisperConfig {
            model,
            vad_model,
            threads: default_threads(),
        })
        .map_err(failed)?,
    );
    *loaded = Some(LoadedModel {
        choice,
        transcriber: transcriber.clone(),
    });
    Ok(transcriber)
}
