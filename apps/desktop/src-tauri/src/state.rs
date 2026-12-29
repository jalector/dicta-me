//! Estado de la app: la sesión de dictado, el modelo cargado y en qué punto está la
//! app (RF-06, RF-07).
//!
//! `AppStatus` resume el arranque, los cambios de estado de la sesión y la salida.
//! La bandeja lo muestra (ADR 0020), y el reinicio de la sesión espera sus cambios
//! (ADR 0022).

use std::sync::{Condvar, Mutex, PoisonError};

use dicta_adapters::whisper::SharedTranscriber;
use dicta_core::model::ModelChoice;
use dicta_core::session::DictationSession;
use dicta_core::state::SessionState;

use crate::StartError;

/// Motivo por el que la app no puede dictar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartFailure {
    /// El procesador no tiene las instrucciones que usa whisper.cpp.
    UnsupportedCpu,
    /// Falta el modelo de voz o el del VAD.
    ModelMissing,
    /// No se pudo registrar el atajo, por ejemplo porque otra app lo usa.
    Hotkey,
    /// Falló otra cosa: la carpeta de datos, los ajustes o la carga del modelo.
    Other,
}

impl From<&StartError> for StartFailure {
    fn from(error: &StartError) -> Self {
        match error {
            StartError::UnsupportedCpu => Self::UnsupportedCpu,
            StartError::MissingModel(_) => Self::ModelMissing,
            StartError::Hotkey(_) => Self::Hotkey,
            StartError::Failed(_) => Self::Other,
        }
    }
}

/// En qué punto está la app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStatus {
    /// Cargando el modelo y registrando el atajo.
    Starting,
    /// En reposo, lista para dictar.
    Ready,
    /// Dictando: grabando, transcribiendo o pegando.
    Busy,
    /// En pausa desde la bandeja.
    Paused,
    /// Sin dictado, porque falló el arranque.
    Unavailable(StartFailure),
    /// Saliendo. Es definitivo.
    Quitting,
}

impl From<SessionState> for AppStatus {
    fn from(state: SessionState) -> Self {
        match state {
            // El error es transitorio: la sesión vuelve sola a reposo.
            SessionState::Idle | SessionState::Error(_) => Self::Ready,
            SessionState::Recording | SessionState::Transcribing | SessionState::Inserting => {
                Self::Busy
            }
            SessionState::Paused => Self::Paused,
        }
    }
}

/// Modelo de voz en memoria. Sobrevive a la sesión que lo usa.
pub struct LoadedModel {
    pub choice: ModelChoice,
    pub transcriber: SharedTranscriber,
}

/// Lo que está en marcha: la sesión y el modelo que reutiliza la siguiente.
#[derive(Default)]
pub struct Runtime {
    pub session: Option<DictationSession>,
    pub model: Option<LoadedModel>,
}

/// `AppStatus` y cuántas veces ha cambiado.
struct StatusCell {
    status: AppStatus,
    changes: u64,
}

/// Estado compartido de la app. Vive en el estado administrado de Tauri.
pub struct AppState {
    /// El hilo que arranca, reinicia o cierra la sesión toma el candado hasta
    /// terminar. El hilo principal nunca lo espera.
    runtime: Mutex<Runtime>,
    status: Mutex<StatusCell>,
    /// Avisa cada cambio de `status` a quien espera en `wait_change`.
    changed: Condvar,
}

impl AppState {
    /// La app empieza en `Starting` y sin sesión.
    pub fn new() -> Self {
        Self {
            runtime: Mutex::new(Runtime::default()),
            status: Mutex::new(StatusCell {
                status: AppStatus::Starting,
                changes: 0,
            }),
            changed: Condvar::new(),
        }
    }

    pub fn runtime(&self) -> &Mutex<Runtime> {
        &self.runtime
    }

    pub fn status(&self) -> AppStatus {
        self.snapshot().0
    }

    /// Estado actual y número de cambios hasta ahora, para `wait_change`.
    pub fn snapshot(&self) -> (AppStatus, u64) {
        let cell = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        (cell.status, cell.changes)
    }

    /// Bloquea hasta que haya un cambio posterior a `seen` y devuelve el estado y el
    /// número de cambios.
    ///
    /// Compara el número y no el estado: así ve también un cambio que va y vuelve,
    /// como `Ready` → `Busy` → `Ready`. Nunca se llama desde el hilo principal.
    pub fn wait_change(&self, seen: u64) -> (AppStatus, u64) {
        let cell = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        let cell = self
            .changed
            .wait_while(cell, |cell| cell.changes == seen)
            .unwrap_or_else(PoisonError::into_inner);
        (cell.status, cell.changes)
    }

    /// La sesión arrancó. Pasa a `Ready` solo si la app sigue en `Starting`: un
    /// dictado puede empezar antes de que el hilo de arranque termine.
    pub fn started(&self) -> Option<AppStatus> {
        self.update(|current| (current == AppStatus::Starting).then_some(AppStatus::Ready))
    }

    /// El arranque falló y la app queda sin dictado.
    pub fn start_failed(&self, failure: StartFailure) -> Option<AppStatus> {
        self.update(|current| {
            (current == AppStatus::Starting).then_some(AppStatus::Unavailable(failure))
        })
    }

    /// La sesión se va a reiniciar. Solo desde `Paused` o `Unavailable`, donde no hay
    /// ningún dictado en curso (ADR 0022).
    pub fn restarting(&self) -> Option<AppStatus> {
        self.update(|current| {
            matches!(current, AppStatus::Paused | AppStatus::Unavailable(_))
                .then_some(AppStatus::Starting)
        })
    }

    /// La sesión avisó un cambio de estado.
    pub fn session_changed(&self, state: SessionState) -> Option<AppStatus> {
        self.update(|_| Some(AppStatus::from(state)))
    }

    /// Empieza la salida. Devuelve `false` si ya había empezado.
    pub fn begin_quit(&self) -> bool {
        self.update(|_| Some(AppStatus::Quitting)).is_some()
    }

    /// Aplica `change` al estado actual y devuelve el estado nuevo si cambió.
    /// `Quitting` es definitivo: ningún cambio lo sustituye.
    fn update(&self, change: impl FnOnce(AppStatus) -> Option<AppStatus>) -> Option<AppStatus> {
        let mut cell = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        if cell.status == AppStatus::Quitting {
            return None;
        }
        let next = change(cell.status).filter(|next| *next != cell.status)?;
        cell.status = next;
        cell.changes += 1;
        self.changed.notify_all();
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use dicta_core::error::CoreError;
    use dicta_core::state::SessionError;

    use super::*;

    #[test]
    fn rf06_session_states_map_to_app_status() {
        let rows = [
            (SessionState::Idle, AppStatus::Ready),
            (SessionState::Recording, AppStatus::Busy),
            (SessionState::Transcribing, AppStatus::Busy),
            (SessionState::Inserting, AppStatus::Busy),
            (SessionState::Paused, AppStatus::Paused),
            (
                SessionState::Error(SessionError::Microphone),
                AppStatus::Ready,
            ),
            (
                SessionState::Error(SessionError::NoSpeech),
                AppStatus::Ready,
            ),
            (
                SessionState::Error(SessionError::Transcription),
                AppStatus::Ready,
            ),
            (SessionState::Error(SessionError::Paste), AppStatus::Ready),
        ];

        for (session, expected) in rows {
            assert_eq!(AppStatus::from(session), expected, "{session:?}");
        }
    }

    #[test]
    fn rf06_quitting_status_is_final() {
        let state = AppState::new();

        assert!(state.begin_quit());

        assert_eq!(state.started(), None);
        assert_eq!(state.start_failed(StartFailure::Other), None);
        assert_eq!(state.session_changed(SessionState::Recording), None);
        assert_eq!(state.session_changed(SessionState::Idle), None);
        assert!(!state.begin_quit());
        assert_eq!(state.status(), AppStatus::Quitting);
    }

    #[test]
    fn rf06_ready_does_not_overwrite_a_newer_status() {
        let fresh = AppState::new();
        assert_eq!(fresh.started(), Some(AppStatus::Ready));

        // El atajo queda registrado antes de que el hilo de arranque guarde la
        // sesión, así que un dictado puede empezar antes.
        let dictating = AppState::new();
        assert_eq!(
            dictating.session_changed(SessionState::Recording),
            Some(AppStatus::Busy)
        );
        assert_eq!(dictating.started(), None);
        assert_eq!(dictating.status(), AppStatus::Busy);

        let quitting = AppState::new();
        quitting.begin_quit();
        assert_eq!(quitting.started(), None);
        assert_eq!(quitting.status(), AppStatus::Quitting);
    }

    #[test]
    fn rf07_wait_change_sees_a_status_that_goes_and_returns() {
        let state = AppState::new();
        state.started();
        let (status, seen) = state.snapshot();
        assert_eq!(status, AppStatus::Ready);

        // Un dictado muy corto termina antes de que alguien empiece a esperar.
        state.session_changed(SessionState::Recording);
        state.session_changed(SessionState::Idle);

        // No se bloquea, aunque el estado sea el mismo que antes.
        let (status, now) = state.wait_change(seen);
        assert_eq!(status, AppStatus::Ready);
        assert_eq!(now, seen + 2);
    }

    #[test]
    fn rf07_restarting_only_from_paused_or_unavailable() {
        let paused = AppState::new();
        paused.session_changed(SessionState::Paused);
        assert_eq!(paused.restarting(), Some(AppStatus::Starting));
        // El arranque de la sesión nueva sigue el camino normal.
        assert_eq!(paused.started(), Some(AppStatus::Ready));

        let unavailable = AppState::new();
        unavailable.start_failed(StartFailure::Hotkey);
        assert_eq!(unavailable.restarting(), Some(AppStatus::Starting));
        assert_eq!(
            unavailable.start_failed(StartFailure::Other),
            Some(AppStatus::Unavailable(StartFailure::Other))
        );

        for session in [SessionState::Idle, SessionState::Recording] {
            let state = AppState::new();
            state.session_changed(session);
            assert_eq!(state.restarting(), None, "{session:?}");
        }
        let quitting = AppState::new();
        quitting.begin_quit();
        assert_eq!(quitting.restarting(), None);
    }

    #[test]
    fn rf01_classifies_start_errors() {
        let rows = [
            (StartError::UnsupportedCpu, StartFailure::UnsupportedCpu),
            (
                StartError::MissingModel(PathBuf::from("ggml-base-q5_1.bin")),
                StartFailure::ModelMissing,
            ),
            (
                StartError::from(CoreError::Hotkey("Ctrl+Alt+Space".into())),
                StartFailure::Hotkey,
            ),
            (
                StartError::from(CoreError::Storage("disco lleno".into())),
                StartFailure::Other,
            ),
            (
                StartError::from(CoreError::Transcription("modelo dañado".into())),
                StartFailure::Other,
            ),
            (
                StartError::Failed("sin carpeta de datos".into()),
                StartFailure::Other,
            ),
        ];

        for (error, expected) in rows {
            assert_eq!(StartFailure::from(&error), expected, "{error}");
        }
    }
}
