//! Eventos hacia la interfaz (RF-05, RF-09): los de la sesión y el nivel de audio.
//!
//! El contrato de la sesión es fijo desde M3 (ADR 0017): la interfaz de M4 solo los
//! escucha. El nivel de audio llega con M4 (ADR 0018). Los valores van en inglés y
//! camelCase porque son identificadores de código; los textos en español los pone
//! la interfaz.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dicta_adapters::audio::LevelCallback;
use dicta_core::model::HistoryEntry;
use dicta_core::ports::{SessionEvent, SessionObserver};
use dicta_core::state::{SessionError, SessionState};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::tray;

/// La sesión cambió de estado. Payload: [`StatePayload`].
pub const STATE_CHANGED: &str = "session:state-changed";
/// La sesión guardó un texto en el historial. Payload: [`HistoryPayload`].
pub const HISTORY_ADDED: &str = "session:history-added";
/// Nivel del micrófono, 20 veces por segundo mientras graba. Payload: [`LevelPayload`].
#[cfg(not(feature = "e2e"))]
pub const AUDIO_LEVEL: &str = "audio:level";

/// Payload de los eventos de nivel: el nivel de 0.0 a 1.0. Nunca lleva audio (RNF-03).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LevelPayload {
    pub level: f32,
}

impl From<f32> for LevelPayload {
    fn from(level: f32) -> Self {
        Self { level }
    }
}

/// Callback de nivel para el micrófono: emite `event` a todas las ventanas, con
/// [`LevelPayload`]. Es [`AUDIO_LEVEL`] al dictar, y otro evento en la prueba de
/// micrófono.
///
/// Corre en el hilo de audio de cpal, y `emit` solo encola el evento. No escribe en
/// la consola, ni siquiera en modo dev: serían 20 líneas por segundo.
pub fn level_emitter(app: AppHandle, event: &'static str) -> LevelCallback {
    Arc::new(move |level| {
        let _ = app.emit(event, LevelPayload::from(level));
    })
}

/// Payload de [`STATE_CHANGED`]. `error` solo tiene valor cuando `state` es `"error"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatePayload {
    pub state: &'static str,
    pub error: Option<&'static str>,
}

impl From<SessionState> for StatePayload {
    fn from(state: SessionState) -> Self {
        let (state, error) = match state {
            SessionState::Idle => ("idle", None),
            SessionState::Recording => ("recording", None),
            SessionState::Transcribing => ("transcribing", None),
            SessionState::Inserting => ("inserting", None),
            SessionState::Paused => ("paused", None),
            SessionState::Error(error) => ("error", Some(error_name(error))),
        };
        Self { state, error }
    }
}

fn error_name(error: SessionError) -> &'static str {
    match error {
        SessionError::Microphone => "microphone",
        SessionError::NoSpeech => "noSpeech",
        SessionError::Transcription => "transcription",
        SessionError::Paste => "paste",
    }
}

/// Payload de [`HISTORY_ADDED`]: el texto y la fecha, como en `history.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPayload {
    pub text: String,
    /// Milisegundos desde el 1 de enero de 1970 (UTC).
    pub created_at: u64,
}

impl From<HistoryEntry> for HistoryPayload {
    fn from(entry: HistoryEntry) -> Self {
        Self {
            text: entry.text,
            created_at: to_millis(entry.created_at),
        }
    }
}

/// Milisegundos desde 1970. Una fecha anterior cuenta como 0, igual que en
/// `history.json`.
fn to_millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Emite `event` a todas las ventanas. En modo dev, la consola también muestra el
/// evento con su payload.
///
/// `AppHandle::emit` solo encola el evento para las ventanas: no bloquea el hilo
/// que lo llama.
pub fn emit_logged<P: Serialize + Clone>(app: &AppHandle, event: &str, payload: P) {
    if cfg!(debug_assertions) {
        let json = serde_json::to_string(&payload).unwrap_or_default();
        eprintln!("dicta-me: {event} {json}");
    }
    if let Err(e) = app.emit(event, payload) {
        eprintln!("dicta-me: no se pudo emitir el evento {event}. {e}");
    }
}

/// Adaptador de `SessionObserver`: emite cada aviso de la sesión como evento de
/// Tauri a todas las ventanas. Además lleva cada cambio de estado a `AppStatus` y
/// avisa a la bandeja.
pub struct TauriSessionObserver {
    app: AppHandle,
}

impl TauriSessionObserver {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    fn emit<P: Serialize + Clone>(&self, event: &str, payload: P) {
        emit_logged(&self.app, event, payload);
    }
}

impl SessionObserver for TauriSessionObserver {
    fn notify(&self, event: SessionEvent) {
        match event {
            SessionEvent::StateChanged(state) => {
                let changed = self
                    .app
                    .try_state::<AppState>()
                    .and_then(|app_state| app_state.session_changed(state));
                if changed.is_some() {
                    // Solo encola el cambio en el hilo principal: no bloquea la sesión.
                    tray::refresh(&self.app);
                }
                self.emit(STATE_CHANGED, StatePayload::from(state));
            }
            SessionEvent::HistoryAdded(entry) => {
                self.emit(HISTORY_ADDED, HistoryPayload::from(entry));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn json<T: Serialize>(payload: &T) -> String {
        serde_json::to_string(payload).expect("payload serializable")
    }

    #[test]
    fn rf05_maps_every_state_to_its_payload() {
        let rows = [
            (SessionState::Idle, r#"{"state":"idle","error":null}"#),
            (
                SessionState::Recording,
                r#"{"state":"recording","error":null}"#,
            ),
            (
                SessionState::Transcribing,
                r#"{"state":"transcribing","error":null}"#,
            ),
            (
                SessionState::Inserting,
                r#"{"state":"inserting","error":null}"#,
            ),
            (SessionState::Paused, r#"{"state":"paused","error":null}"#),
            (
                SessionState::Error(SessionError::Microphone),
                r#"{"state":"error","error":"microphone"}"#,
            ),
            (
                SessionState::Error(SessionError::NoSpeech),
                r#"{"state":"error","error":"noSpeech"}"#,
            ),
            (
                SessionState::Error(SessionError::Transcription),
                r#"{"state":"error","error":"transcription"}"#,
            ),
            (
                SessionState::Error(SessionError::Paste),
                r#"{"state":"error","error":"paste"}"#,
            ),
        ];

        for (state, expected) in rows {
            assert_eq!(json(&StatePayload::from(state)), expected, "{state:?}");
        }
    }

    #[test]
    fn rf05_maps_level_to_payload() {
        assert_eq!(json(&LevelPayload::from(0.42)), r#"{"level":0.42}"#);
        assert_eq!(json(&LevelPayload::from(0.0)), r#"{"level":0.0}"#);
        assert_eq!(json(&LevelPayload::from(1.0)), r#"{"level":1.0}"#);
    }

    #[test]
    fn rf09_maps_history_entry_to_payload() {
        let entry = HistoryEntry {
            text: "Hola, mundo.".to_owned(),
            created_at: UNIX_EPOCH + Duration::from_millis(1_797_379_200_123),
        };

        let payload = HistoryPayload::from(entry);

        assert_eq!(
            payload,
            HistoryPayload {
                text: "Hola, mundo.".to_owned(),
                created_at: 1_797_379_200_123,
            }
        );
        assert_eq!(
            json(&payload),
            r#"{"text":"Hola, mundo.","createdAt":1797379200123}"#
        );
    }
}
