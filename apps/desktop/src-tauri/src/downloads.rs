//! Descarga de modelos en segundo plano (RF-08): su estado, su hilo y sus comandos.
//! Ver ADR 0024.
//!
//! La descarga vive en Rust y no en la ventana: cerrarla no la detiene. Al terminar,
//! aplica el modelo con el mismo camino que `set_model`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use dicta_adapters::download::{DownloadError, download, partial_size};
use dicta_adapters::models::{ModelFile, missing_files, models_dir, voice_model};
use dicta_core::model::ModelChoice;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::events::emit_logged;
use crate::notices::{self, Notice};
use crate::settings::{self, ModelPayload, SettingsError};
use crate::settings_window::{self, SettingsTab};
use crate::state::{AppState, AppStatus, StartFailure};
use crate::tray;
use crate::welcome_window::WELCOME_LABEL;

/// Avance o cambio de estado de la descarga. Payload: [`DownloadPayload`].
pub const MODEL_DOWNLOAD: &str = "model:download";

/// Tiempo mínimo entre dos avisos de avance: 10 por segundo.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// En qué punto está la descarga. Solo hay una a la vez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadState {
    Idle,
    /// Los bytes cuentan todos los archivos que faltaban, también el VAD.
    Downloading {
        model: ModelChoice,
        downloaded: u64,
        total: u64,
    },
    /// Los archivos ya están. La sesión se reinicia, y antes espera a que termine un
    /// dictado en curso.
    Applying {
        model: ModelChoice,
    },
    Failed {
        model: ModelChoice,
        error: DownloadFailure,
    },
}

/// Por qué falló la descarga. Los textos en español los pone la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadFailure {
    Network,
    Storage,
    Checksum,
}

/// `DownloadState` para la interfaz, por ejemplo
/// `{ "state": "applying", "model": "fast" }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DownloadPayload {
    Idle,
    Downloading {
        model: ModelPayload,
        downloaded: u64,
        total: u64,
    },
    Applying {
        model: ModelPayload,
    },
    Failed {
        model: ModelPayload,
        error: DownloadFailure,
    },
}

impl From<DownloadState> for DownloadPayload {
    fn from(state: DownloadState) -> Self {
        match state {
            DownloadState::Idle => Self::Idle,
            DownloadState::Downloading {
                model,
                downloaded,
                total,
            } => Self::Downloading {
                model: model.into(),
                downloaded,
                total,
            },
            DownloadState::Applying { model } => Self::Applying {
                model: model.into(),
            },
            DownloadState::Failed { model, error } => Self::Failed {
                model: model.into(),
                error,
            },
        }
    }
}

/// Un modelo de voz, como lo ve la interfaz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelInfo {
    pub name: ModelPayload,
    /// Bytes del modelo de voz, sin el VAD.
    pub size: u64,
    /// El modelo y el VAD están completos.
    pub installed: bool,
    /// Bytes de una descarga a medias del modelo de voz.
    pub partial: u64,
}

impl ModelInfo {
    fn read(models: &Path, choice: ModelChoice) -> Self {
        let voice = voice_model(choice);
        Self {
            name: choice.into(),
            size: voice.size,
            installed: missing_files(models, choice).is_empty(),
            partial: partial_size(models, voice),
        }
    }
}

/// Respuesta de [`get_models`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelsPayload {
    pub models: Vec<ModelInfo>,
    pub download: DownloadPayload,
}

/// La descarga de la app. Vive en el estado administrado de Tauri.
pub struct Downloads {
    state: Mutex<DownloadState>,
    cancel: AtomicBool,
}

impl Downloads {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(DownloadState::Idle),
            cancel: AtomicBool::new(false),
        }
    }

    pub fn state(&self) -> DownloadState {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Porcentaje entero de la descarga en curso, para la bandeja.
    pub fn percent(&self) -> Option<u8> {
        match self.state() {
            DownloadState::Downloading {
                downloaded, total, ..
            } => (downloaded * 100)
                .checked_div(total)
                .and_then(|percent| u8::try_from(percent).ok()),
            _ => None,
        }
    }

    /// Empieza una descarga si no hay otra en curso y devuelve los archivos que
    /// faltan. Así dos hilos nunca escriben el mismo `.part`.
    fn begin(&self, models: &Path, model: ModelChoice) -> Option<Batch> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !matches!(*state, DownloadState::Idle | DownloadState::Failed { .. }) {
            return None;
        }
        let batch = Batch::new(models, model);
        self.cancel.store(false, Ordering::Relaxed);
        *state = batch.state();
        Some(batch)
    }

    fn set(&self, state: DownloadState) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }
}

/// Archivos que faltan para un modelo, con lo que ya está en disco de cada uno.
struct Batch {
    model: ModelChoice,
    files: Vec<(&'static ModelFile, u64)>,
}

impl Batch {
    fn new(models: &Path, model: ModelChoice) -> Self {
        let files = missing_files(models, model)
            .into_iter()
            .map(|file| (file, partial_size(models, file)))
            .collect();
        Self { model, files }
    }

    fn state(&self) -> DownloadState {
        DownloadState::Downloading {
            model: self.model,
            downloaded: self.files.iter().map(|(_, on_disk)| on_disk).sum(),
            total: self.files.iter().map(|(file, _)| file.size).sum(),
        }
    }

    /// Baja los archivos en orden. `on_progress` recibe el avance de todos juntos.
    fn fetch(
        &mut self,
        models: &Path,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(DownloadState),
    ) -> Result<(), DownloadError> {
        for index in 0..self.files.len() {
            let (file, _) = self.files[index];
            download(file, models, cancel, &mut |on_disk| {
                self.files[index].1 = on_disk;
                on_progress(self.state());
            })?;
            // Con el `.part` ya completo no hubo ningún aviso.
            self.files[index].1 = file.size;
        }
        // La persona canceló mientras se comprobaba el último archivo: ya está en
        // disco, pero no se cambia de modelo.
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        Ok(())
    }
}

/// Los dos modelos y la descarga en curso.
///
/// El detalle de un error solo sale en stderr.
#[tauri::command(async)]
pub fn get_models(app: AppHandle) -> Result<ModelsPayload, ()> {
    let models = models_folder(&app).map_err(|e| eprintln!("dicta-me: {e}"))?;
    Ok(ModelsPayload {
        models: [ModelChoice::Fast, ModelChoice::Accurate]
            .map(|choice| ModelInfo::read(&models, choice))
            .into(),
        download: app.state::<Downloads>().state().into(),
    })
}

/// Descarga lo que falte para `model` y lo aplica al terminar. No hace nada si ya hay
/// una descarga en curso.
#[tauri::command(async)]
pub fn start_download(app: AppHandle, model: ModelPayload) {
    let model = ModelChoice::from(model);
    let downloads = app.state::<Downloads>();
    let models = match models_folder(&app) {
        Ok(models) => models,
        Err(e) => {
            eprintln!("dicta-me: {e}");
            return;
        }
    };
    let Some(batch) = downloads.begin(&models, model) else {
        return;
    };
    announce(&app);

    let handle = app.clone();
    let spawned = thread::Builder::new()
        .name("dicta-descarga".into())
        .spawn(move || run(&handle, &models, batch));
    if let Err(e) = spawned {
        eprintln!("dicta-me: no se pudo crear el hilo de la descarga. {e}");
        change(
            &app,
            DownloadState::Failed {
                model,
                error: DownloadFailure::Storage,
            },
        );
    }
}

/// Cancela la descarga en curso y conserva lo descargado. El estado pasa a `idle`
/// cuando el hilo termina; con la red colgada tarda hasta 20 s.
#[tauri::command]
pub fn cancel_download(app: AppHandle) {
    app.state::<Downloads>()
        .cancel
        .store(true, Ordering::Relaxed);
}

/// Cuerpo del hilo `dicta-descarga`.
fn run(app: &AppHandle, models: &Path, mut batch: Batch) {
    let downloads = app.state::<Downloads>();
    let model = batch.model;
    let mut last_event = Instant::now();
    let mut last_percent = downloads.percent();

    let fetched = batch.fetch(models, &downloads.cancel, &mut |state| {
        downloads.set(state);
        if last_event.elapsed() >= PROGRESS_INTERVAL {
            last_event = Instant::now();
            // Sin pasar por la consola del modo dev: serían 10 líneas por segundo.
            let _ = app.emit(MODEL_DOWNLOAD, DownloadPayload::from(state));
        }
        let percent = downloads.percent();
        if percent != last_percent {
            last_percent = percent;
            tray::refresh(app);
        }
    });

    let (state, notice) = match fetched {
        Ok(()) => {
            change(app, DownloadState::Applying { model });
            let applied = settings::apply_model(app, model).map(drop);
            let status = app.state::<AppState>().status();
            let welcome_open = app.get_webview_window(WELCOME_LABEL).is_some();
            if needs_general(status, welcome_open) {
                settings_window::open(app, Some(SettingsTab::General));
            }
            outcome(model, applied, status)
        }
        Err(error) => {
            eprintln!("dicta-me: {error}");
            match failure(&error) {
                Some(error) => (
                    DownloadState::Failed { model, error },
                    Some(Notice::DownloadFailed),
                ),
                None => (DownloadState::Idle, None),
            }
        }
    };
    change(app, state);
    if let Some(notice) = notice {
        notices::emit_without_windows(app, notice);
    }
}

/// Motivo que ve la persona, o `None` si ella canceló.
fn failure(error: &DownloadError) -> Option<DownloadFailure> {
    match error {
        DownloadError::Network(_) => Some(DownloadFailure::Network),
        DownloadError::Storage(_) => Some(DownloadFailure::Storage),
        DownloadError::Checksum => Some(DownloadFailure::Checksum),
        DownloadError::Cancelled => None,
    }
}

/// Si hay que abrir General para elegir otro atajo, como al arrancar (ADR 0023). El
/// primer arranque ya lo permite en su último paso.
fn needs_general(status: AppStatus, welcome_open: bool) -> bool {
    status == AppStatus::Unavailable(StartFailure::Hotkey) && !welcome_open
}

/// Estado final y aviso de la píldora después de aplicar el modelo. `status` es el de
/// la app al terminar.
fn outcome(
    model: ModelChoice,
    applied: Result<(), SettingsError>,
    status: AppStatus,
) -> (DownloadState, Option<Notice>) {
    let failed = |error| {
        (
            DownloadState::Failed { model, error },
            Some(Notice::DownloadFailed),
        )
    };
    match (applied, status) {
        (Err(SettingsError::Storage), _) => failed(DownloadFailure::Storage),
        // Un archivo que ya estaba en disco resultó dañado y se borró: Reintentar baja
        // solo ese.
        (Err(SettingsError::ModelMissing), _)
        | (_, AppStatus::Unavailable(StartFailure::ModelMissing)) => {
            failed(DownloadFailure::Checksum)
        }
        // El arranque ya avisó por qué no hay dictado, o la app se cierra.
        (Err(_), _) | (Ok(()), AppStatus::Quitting) => (DownloadState::Idle, None),
        // Sigue sin dictado por el mismo motivo que antes, y el arranque no lo repite.
        (Ok(()), AppStatus::Unavailable(failure)) => {
            (DownloadState::Idle, Notice::for_failure(failure))
        }
        (Ok(()), _) => (DownloadState::Idle, Some(Notice::ModelReady)),
    }
}

/// Cambia el estado y lo avisa.
fn change(app: &AppHandle, state: DownloadState) {
    app.state::<Downloads>().set(state);
    announce(app);
}

/// Avisa el estado actual a las ventanas y a la bandeja.
fn announce(app: &AppHandle) {
    let state = app.state::<Downloads>().state();
    emit_logged(app, MODEL_DOWNLOAD, DownloadPayload::from(state));
    tray::refresh(app);
}

fn models_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(models_dir(&app.path().app_data_dir()?))
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};

    use dicta_adapters::models::VAD_MODEL;

    use super::*;

    const FAST: ModelChoice = ModelChoice::Fast;

    fn json<T: Serialize>(value: &T) -> String {
        serde_json::to_string(value).expect("valor serializable")
    }

    fn create(models: &Path, name: &str, size: u64) {
        File::create(models.join(name))
            .and_then(|created| created.set_len(size))
            .expect("archivo de prueba");
    }

    fn downloading(downloaded: u64, total: u64) -> DownloadState {
        DownloadState::Downloading {
            model: FAST,
            downloaded,
            total,
        }
    }

    #[test]
    fn rf08_taken_hotkey_opens_general_only_without_welcome() {
        let taken = AppStatus::Unavailable(StartFailure::Hotkey);
        assert!(needs_general(taken, false));
        // El último paso del primer arranque ya permite elegir otro.
        assert!(!needs_general(taken, true));

        for status in [
            AppStatus::Ready,
            AppStatus::Paused,
            AppStatus::Unavailable(StartFailure::ModelMissing),
            AppStatus::Unavailable(StartFailure::Other),
            AppStatus::Quitting,
        ] {
            assert!(!needs_general(status, false), "{status:?}");
        }
    }

    #[test]
    fn rf08_maps_download_states_to_payload() {
        let failed = |error| DownloadState::Failed {
            model: ModelChoice::Accurate,
            error,
        };
        let rows = [
            (DownloadState::Idle, r#"{"state":"idle"}"#),
            (
                downloading(25, 61),
                r#"{"state":"downloading","model":"fast","downloaded":25,"total":61}"#,
            ),
            (
                DownloadState::Applying { model: FAST },
                r#"{"state":"applying","model":"fast"}"#,
            ),
            (
                failed(DownloadFailure::Network),
                r#"{"state":"failed","model":"accurate","error":"network"}"#,
            ),
            (
                failed(DownloadFailure::Storage),
                r#"{"state":"failed","model":"accurate","error":"storage"}"#,
            ),
            (
                failed(DownloadFailure::Checksum),
                r#"{"state":"failed","model":"accurate","error":"checksum"}"#,
            ),
        ];

        for (state, expected) in rows {
            assert_eq!(json(&DownloadPayload::from(state)), expected);
        }
    }

    #[test]
    fn rf08_only_one_download_at_a_time() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let downloads = Downloads::new();

        // Una cancelación vieja no detiene la descarga nueva.
        downloads.cancel.store(true, Ordering::Relaxed);
        assert!(downloads.begin(dir.path(), FAST).is_some());
        assert!(!downloads.cancel.load(Ordering::Relaxed));

        let started = downloads.state();
        assert!(matches!(started, DownloadState::Downloading { .. }));
        assert!(downloads.begin(dir.path(), ModelChoice::Accurate).is_none());
        assert_eq!(downloads.state(), started);

        downloads.set(DownloadState::Applying { model: FAST });
        assert!(downloads.begin(dir.path(), FAST).is_none());

        downloads.set(DownloadState::Failed {
            model: FAST,
            error: DownloadFailure::Network,
        });
        assert!(downloads.begin(dir.path(), FAST).is_some());
    }

    #[test]
    fn rf08_progress_adds_partial_and_finished_files() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let voice = voice_model(FAST);
        let total = VAD_MODEL.size + voice.size;
        create(dir.path(), &format!("{}.part", voice.name), 1_000);

        let mut batch = Batch::new(dir.path(), FAST);
        assert_eq!(batch.state(), downloading(1_000, total));

        // Termina el VAD y sigue el modelo de voz.
        batch.files[0].1 = VAD_MODEL.size;
        batch.files[1].1 = 5_000;
        assert_eq!(batch.state(), downloading(VAD_MODEL.size + 5_000, total));

        // Si el servidor ignora `Range`, ese archivo vuelve a empezar.
        batch.files[1].1 = 10;
        assert_eq!(batch.state(), downloading(VAD_MODEL.size + 10, total));

        // Un archivo que ya está no cuenta.
        create(dir.path(), VAD_MODEL.name, VAD_MODEL.size);
        let batch = Batch::new(dir.path(), FAST);
        assert_eq!(batch.state(), downloading(1_000, voice.size));
    }

    #[test]
    fn rf08_percent_only_while_downloading() {
        let downloads = Downloads::new();
        let rows = [
            (DownloadState::Idle, None),
            (downloading(0, 200), Some(0)),
            (downloading(85, 200), Some(42)),
            (downloading(199, 200), Some(99)),
            (downloading(200, 200), Some(100)),
            // Los archivos ya estaban: no hay nada que medir.
            (downloading(0, 0), None),
            (DownloadState::Applying { model: FAST }, None),
        ];

        for (state, expected) in rows {
            downloads.set(state);
            assert_eq!(downloads.percent(), expected, "{state:?}");
        }
    }

    #[test]
    fn rf08_lists_installed_and_partial_models() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let fast = voice_model(FAST);
        let accurate = voice_model(ModelChoice::Accurate);
        create(dir.path(), fast.name, fast.size);
        create(dir.path(), &format!("{}.part", accurate.name), 1_000);
        let read = || {
            [FAST, ModelChoice::Accurate].map(|choice| json(&ModelInfo::read(dir.path(), choice)))
        };

        // Sin el VAD, el modelo rápido no sirve todavía.
        assert_eq!(
            read(),
            [
                r#"{"name":"fast","size":59707625,"installed":false,"partial":0}"#,
                r#"{"name":"accurate","size":190085487,"installed":false,"partial":1000}"#,
            ]
        );

        create(dir.path(), VAD_MODEL.name, VAD_MODEL.size);
        assert_eq!(
            read()[0],
            r#"{"name":"fast","size":59707625,"installed":true,"partial":0}"#
        );
    }

    #[test]
    fn rf08_cancelling_is_not_a_failure() {
        let rows = [
            (
                DownloadError::Network("sin red".into()),
                Some(DownloadFailure::Network),
            ),
            (
                DownloadError::Storage("disco lleno".into()),
                Some(DownloadFailure::Storage),
            ),
            (DownloadError::Checksum, Some(DownloadFailure::Checksum)),
            (DownloadError::Cancelled, None),
        ];

        for (error, expected) in rows {
            assert_eq!(failure(&error), expected, "{error}");
        }
    }

    #[test]
    fn rf08_cancel_while_checking_the_last_file_does_not_apply_it() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        // Sin archivos por bajar, solo queda mirar la cancelación.
        let mut batch = Batch {
            model: FAST,
            files: Vec::new(),
        };

        let mut fetch =
            |cancelled| batch.fetch(dir.path(), &AtomicBool::new(cancelled), &mut |_| {});

        assert_eq!(fetch(false), Ok(()));
        assert_eq!(fetch(true), Err(DownloadError::Cancelled));
        assert_eq!(fs::read_dir(dir.path()).expect("carpeta").count(), 0);
    }

    #[test]
    fn rf08_outcome_after_applying_the_model() {
        let failed = |error| DownloadState::Failed { model: FAST, error };
        let hotkey = AppStatus::Unavailable(StartFailure::Hotkey);
        let missing = AppStatus::Unavailable(StartFailure::ModelMissing);
        let rows = [
            (
                Ok(()),
                AppStatus::Ready,
                (DownloadState::Idle, Some(Notice::ModelReady)),
            ),
            // La persona ya empezó a dictar, o tenía la app en pausa.
            (
                Ok(()),
                AppStatus::Paused,
                (DownloadState::Idle, Some(Notice::ModelReady)),
            ),
            // El modelo está listo, pero no se puede dictar.
            (
                Ok(()),
                hotkey,
                (DownloadState::Idle, Some(Notice::HotkeyUnavailable)),
            ),
            (
                Err(SettingsError::StartFailed),
                hotkey,
                (DownloadState::Idle, None),
            ),
            (Ok(()), AppStatus::Quitting, (DownloadState::Idle, None)),
            // Lo descargado está bien, pero otro archivo estaba dañado.
            (
                Ok(()),
                missing,
                (
                    failed(DownloadFailure::Checksum),
                    Some(Notice::DownloadFailed),
                ),
            ),
            (
                Err(SettingsError::ModelMissing),
                AppStatus::Ready,
                (
                    failed(DownloadFailure::Checksum),
                    Some(Notice::DownloadFailed),
                ),
            ),
            (
                Err(SettingsError::Storage),
                AppStatus::Ready,
                (
                    failed(DownloadFailure::Storage),
                    Some(Notice::DownloadFailed),
                ),
            ),
        ];

        for (applied, status, expected) in rows {
            assert_eq!(
                outcome(FAST, applied, status),
                expected,
                "{applied:?}, {status:?}"
            );
        }
    }
}
