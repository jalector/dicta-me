//! Estado de la app: la sesión de dictado y en qué punto está la app (RF-06).
//!
//! `AppStatus` resume el arranque, los cambios de estado de la sesión y la salida.
//! La bandeja lo muestra.

use std::sync::{Mutex, PoisonError};

use dicta_core::session::DictationSession;
use dicta_core::state::SessionState;

use crate::StartError;

/// Motivo por el que la app no puede dictar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartFailure {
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

/// Estado compartido de la app. Vive en el estado administrado de Tauri.
pub struct AppState {
    /// El hilo de arranque guarda aquí la sesión y toma el candado hasta terminar.
    session: Mutex<Option<DictationSession>>,
    status: Mutex<AppStatus>,
}

impl AppState {
    /// La app empieza en `Starting` y sin sesión.
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
            status: Mutex::new(AppStatus::Starting),
        }
    }

    pub fn session(&self) -> &Mutex<Option<DictationSession>> {
        &self.session
    }

    // La bandeja lo lee a partir del paso 3 de SPEC 04.
    #[allow(dead_code)]
    pub fn status(&self) -> AppStatus {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner)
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

    /// La sesión avisó un cambio de estado.
    pub fn session_changed(&self, state: SessionState) -> Option<AppStatus> {
        self.update(|_| Some(AppStatus::from(state)))
    }

    /// Empieza la salida. Devuelve `false` si ya había empezado.
    // La bandeja lo usa a partir del paso 3 de SPEC 04.
    #[allow(dead_code)]
    pub fn begin_quit(&self) -> bool {
        self.update(|_| Some(AppStatus::Quitting)).is_some()
    }

    /// Aplica `change` al estado actual y devuelve el estado nuevo si cambió.
    /// `Quitting` es definitivo: ningún cambio lo sustituye.
    fn update(&self, change: impl FnOnce(AppStatus) -> Option<AppStatus>) -> Option<AppStatus> {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        if *status == AppStatus::Quitting {
            return None;
        }
        let next = change(*status).filter(|next| *next != *status)?;
        *status = next;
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
    fn rf01_classifies_start_errors() {
        let rows = [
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
