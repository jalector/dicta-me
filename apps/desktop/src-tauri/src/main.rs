// Evita que se abra una consola extra en Windows en las compilaciones de release. ¡No borrar!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Raíz de composición de dicta-me: crea los adaptadores, los inyecta en el núcleo
//! y registra los comandos y eventos de Tauri.

mod autostart;
mod downloads;
#[cfg(feature = "e2e")]
mod e2e;
mod events;
mod history;
mod hotkey;
mod mic_test;
mod notices;
mod pill;
mod restart;
mod settings;
mod settings_window;
mod state;
mod tray;
mod welcome_window;
mod window;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::thread;

use dicta_adapters::clipboard::system_inserter;
use dicta_adapters::download;
use dicta_adapters::models::{ModelFile, VAD_MODEL, missing_files, models_dir, voice_model};
use dicta_adapters::storage::{JsonHistoryRepository, JsonSettingsRepository};
use dicta_adapters::whisper::{
    SharedTranscriber, UNSUPPORTED_CPU, WhisperConfig, WhisperTranscriber, cpu_supported,
    default_threads,
};
use dicta_core::error::CoreError;
use dicta_core::model::ModelChoice;
use dicta_core::ports::{AudioSource, SettingsRepository};
use dicta_core::session::{DictationSession, SessionConfig, SessionPorts};
use tauri::{AppHandle, Manager, WindowEvent};

use crate::downloads::Downloads;
use crate::events::TauriSessionObserver;
use crate::hotkey::TauriHotkeyListener;
use crate::mic_test::MicTest;
use crate::notices::Notice;
use crate::settings_window::SettingsTab;
use crate::state::{AppState, AppStatus, LoadedModel, Runtime, StartFailure};
use crate::welcome_window::WELCOME_LABEL;

fn main() {
    tauri::Builder::default()
        // Va antes que los demás plugins: la segunda copia se cierra aquí, sin
        // registrar el atajo ni crear otro icono en la bandeja (ADR 0020). El
        // callback corre en la primera copia, en el hilo principal.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            notices::emit_notice(app, Notice::AlreadyRunning);
            if second_copy_opens_welcome(app.state::<AppState>().status()) {
                welcome_window::open(app);
            } else {
                settings_window::open(app, None);
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .manage(AppState::new())
        .manage(Downloads::new())
        .manage(MicTest::default())
        .setup(|app| {
            // Tauri ya creó la ventana de la píldora, oculta, desde `tauri.conf.json`.
            pill::ignore_clicks(app.handle())?;
            // La bandeja se crea en `Starting` y responde mientras carga el modelo.
            tray::create(app.handle())?;
            spawn_startup(app.handle().clone())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == WELCOME_LABEL && matches!(event, WindowEvent::Destroyed) {
                mic_test::release(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            pill::set_pill_visible,
            notices::startup_notice,
            history::recent_history,
            history::copy_text,
            downloads::get_models,
            downloads::start_download,
            downloads::cancel_download,
            settings::get_settings,
            settings::set_hotkey,
            settings::set_mode,
            settings::set_microphone,
            settings::set_model,
            settings::set_dictionary,
            settings::list_microphones,
            autostart::get_autostart,
            autostart::set_autostart,
            mic_test::start_mic_test,
            mic_test::stop_mic_test,
            welcome_window::close_welcome
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la app de Tauri");
}

/// Qué ventana abre una segunda copia: sin modelo, la de primer arranque. También
/// mientras se descarga, porque la app sigue sin dictado.
fn second_copy_opens_welcome(status: AppStatus) -> bool {
    status == AppStatus::Unavailable(StartFailure::ModelMissing)
}

/// Arranca el dictado en el hilo `dicta-arranque`, para que la bandeja responda
/// mientras carga el modelo (ADR 0020).
///
/// Sin dictado, la app sigue abierta y la bandeja queda gris con el motivo. Si falta el
/// modelo se abre el primer arranque (ADR 0025); en otro caso avisa la píldora. Si el
/// atajo está ocupado, además abre los ajustes para elegir otro (ADR 0023).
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
/// lo avisa y lo devuelve: la píldora muestra el motivo, o se abre el primer arranque
/// si falta el modelo.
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
    match Notice::for_failure(failure) {
        Some(notice) => notices::emit_notice(app, notice),
        None => welcome_window::open(app),
    }
    Some(failure)
}

/// Motivo por el que la app sigue sin dictado.
enum StartError {
    /// El procesador no tiene las instrucciones que usa whisper.cpp (ADR 0029).
    UnsupportedCpu,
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
            Self::UnsupportedCpu => f.write_str(UNSUPPORTED_CPU),
            Self::MissingModel(path) => {
                write!(f, "falta el modelo de voz {}", path.display())
            }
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
    // Va antes que el modelo: nadie debe descargarlo para una app que no va a funcionar.
    if !cpu_supported() {
        return Err(StartError::UnsupportedCpu);
    }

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
            audio: audio_source(app, settings.microphone, &data_dir),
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

/// Micrófono de los ajustes. Su nivel alimenta la onda de la píldora (ADR 0018).
#[cfg(not(feature = "e2e"))]
fn audio_source(
    app: &AppHandle,
    microphone: Option<String>,
    _data_dir: &Path,
) -> Box<dyn AudioSource> {
    use crate::events::{AUDIO_LEVEL, level_emitter};
    use dicta_adapters::audio::CpalAudioSource;

    Box::new(CpalAudioSource::new(microphone).with_level(level_emitter(app.clone(), AUDIO_LEVEL)))
}

/// El WAV de la carpeta de datos, en lugar del micrófono. Es lo único que cambia en la
/// copia de prueba (ADR 0026).
#[cfg(feature = "e2e")]
fn audio_source(
    _app: &AppHandle,
    _microphone: Option<String>,
    data_dir: &Path,
) -> Box<dyn AudioSource> {
    Box::new(e2e::WavAudioSource::new(data_dir))
}

/// Devuelve el modelo de `loaded` si es el elegido. Si no, suelta el anterior antes de
/// cargar el nuevo, para no tener dos en memoria (RNF-05), y lo deja en `loaded`.
///
/// El modelo se conserva aunque después falle el arranque: al elegir otro atajo no se
/// vuelve a cargar.
///
/// Un archivo incompleto o dañado cuenta como faltante, y el dañado se borra (RF-08).
fn load_model(
    models: &Path,
    choice: ModelChoice,
    loaded: &mut Option<LoadedModel>,
) -> Result<SharedTranscriber, StartError> {
    if let Some(current) = loaded.as_ref().filter(|current| current.choice == choice) {
        return Ok(current.transcriber.clone());
    }
    *loaded = None;

    if let Some(file) = missing_files(models, choice).first() {
        return Err(StartError::MissingModel(models.join(file.name)));
    }
    // Si el VAD está dañado, la carga falla igual que con el modelo de voz, y
    // `load_or_discard` solo comprueba ese. Mide menos de 1 MB: comprobarlo no se nota.
    if discard_if_damaged(models, &VAD_MODEL).map_err(failed)? {
        return Err(StartError::MissingModel(models.join(VAD_MODEL.name)));
    }

    let voice = voice_model(choice);
    let transcriber = SharedTranscriber::from(load_or_discard(models, voice, || {
        WhisperTranscriber::new(WhisperConfig {
            model: models.join(voice.name),
            vad_model: models.join(VAD_MODEL.name),
            threads: default_threads(),
        })
    })?);
    *loaded = Some(LoadedModel {
        choice,
        transcriber: transcriber.clone(),
    });
    Ok(transcriber)
}

/// Carga el modelo de voz con `load`. Solo si falla calcula su SHA-256, que con el
/// modelo preciso retrasaría cada arranque: si no coincide, borra el archivo y cuenta
/// como faltante.
fn load_or_discard<T>(
    models: &Path,
    file: &ModelFile,
    load: impl FnOnce() -> Result<T, CoreError>,
) -> Result<T, StartError> {
    load().map_err(|error| match discard_if_damaged(models, file) {
        Ok(true) => StartError::MissingModel(models.join(file.name)),
        Ok(false) => failed(error),
        Err(e) => failed(format!("{error}. No se pudo comprobar el archivo: {e}")),
    })
}

/// Borra el archivo si su SHA-256 no es el esperado, e indica si lo borró.
fn discard_if_damaged(models: &Path, file: &ModelFile) -> io::Result<bool> {
    if download::verify(models, file)? {
        return Ok(false);
    }
    let path = models.join(file.name);
    fs::remove_file(&path)?;
    eprintln!("dicta-me: se borró {}, que estaba dañado", path.display());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::*;

    /// Crea un archivo del tamaño correcto y lleno de ceros.
    fn create_damaged(models: &Path, file: &ModelFile) {
        File::create(models.join(file.name))
            .and_then(|created| created.set_len(file.size))
            .expect("archivo de prueba");
    }

    #[test]
    fn rf08_second_copy_opens_welcome_only_without_model() {
        assert!(second_copy_opens_welcome(AppStatus::Unavailable(
            StartFailure::ModelMissing
        )));

        for status in [
            AppStatus::Starting,
            AppStatus::Ready,
            AppStatus::Busy,
            AppStatus::Paused,
            AppStatus::Unavailable(StartFailure::UnsupportedCpu),
            AppStatus::Unavailable(StartFailure::Hotkey),
            AppStatus::Unavailable(StartFailure::Other),
            AppStatus::Quitting,
        ] {
            assert!(!second_copy_opens_welcome(status), "{status:?}");
        }
    }

    #[test]
    fn rf08_damaged_vad_is_deleted_and_counts_as_missing() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let models = dir.path();
        let voice = voice_model(ModelChoice::Fast);
        create_damaged(models, &VAD_MODEL);
        create_damaged(models, voice);

        let Err(error) = load_model(models, ModelChoice::Fast, &mut None) else {
            panic!("debía faltar el VAD");
        };

        assert!(
            matches!(&error, StartError::MissingModel(path) if *path == models.join(VAD_MODEL.name)),
            "{error}"
        );
        assert_eq!(StartFailure::from(&error), StartFailure::ModelMissing);
        assert_eq!(missing_files(models, ModelChoice::Fast), [&VAD_MODEL]);
    }

    #[test]
    fn rf08_damaged_voice_model_is_deleted_only_after_a_failed_load() {
        const FILE: ModelFile = ModelFile {
            name: "modelo.bin",
            url: "",
            size: 6,
            // SHA-256 de "modelo".
            sha256: "8cce676e2f83bf17677057a2ed35e199bb465755e22987c1cff8c9e8bcd1e480",
        };
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let path = dir.path().join(FILE.name);
        let fails = || Err::<(), _>(CoreError::Transcription("no cargó".into()));

        // Si carga, no se calcula el SHA-256 y el archivo se queda.
        fs::write(&path, "dañado").expect("modelo dañado");
        assert!(load_or_discard(dir.path(), &FILE, || Ok(())).is_ok());
        assert!(path.exists());

        let error = load_or_discard(dir.path(), &FILE, fails).expect_err("no carga");
        assert!(
            matches!(&error, StartError::MissingModel(missing) if *missing == path),
            "{error}"
        );
        assert!(!path.exists());

        // El archivo está bien: el fallo es otro y no se borra nada.
        fs::write(&path, "modelo").expect("modelo correcto");
        let error = load_or_discard(dir.path(), &FILE, fails).expect_err("no carga");
        assert_eq!(StartFailure::from(&error), StartFailure::Other);
        assert!(path.exists());
    }
}
