//! Avisos de la app para la píldora (RF-05): el dictado no pudo arrancar o ya
//! había una copia abierta. Ver ADR 0019 y ADR 0020.
//!
//! La app no tiene ventana principal, así que la píldora muestra el aviso unos
//! segundos y la bandeja conserva el motivo. El detalle del error, como la ruta del
//! modelo, sigue saliendo en stderr.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::events::emit_logged;
use crate::state::{AppState, AppStatus, StartFailure};

/// Aviso de la app. Payload: [`NoticePayload`].
pub const APP_NOTICE: &str = "app:notice";

/// Aviso que muestra la píldora. Los valores van en inglés y camelCase: los textos
/// en español los pone la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notice {
    ModelMissing,
    HotkeyUnavailable,
    StartFailed,
    /// Se abrió una segunda copia, que ya se cerró. No es un error.
    AlreadyRunning,
}

impl From<StartFailure> for Notice {
    fn from(failure: StartFailure) -> Self {
        match failure {
            StartFailure::ModelMissing => Self::ModelMissing,
            StartFailure::Hotkey => Self::HotkeyUnavailable,
            StartFailure::Other => Self::StartFailed,
        }
    }
}

/// Payload de [`APP_NOTICE`], por ejemplo `{ "notice": "modelMissing" }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NoticePayload {
    pub notice: Notice,
}

/// Emite el aviso a todas las ventanas. En modo dev también sale en la consola,
/// igual que los eventos de la sesión.
pub fn emit_notice(app: &AppHandle, notice: Notice) {
    emit_logged(app, APP_NOTICE, NoticePayload { notice });
}

/// Aviso del arranque fallido, o `null` si el dictado arrancó o sigue arrancando.
///
/// La píldora y la pestaña General lo piden al cargar, porque el evento puede salir
/// antes de que ellas escuchen.
#[tauri::command]
pub fn startup_notice(app: AppHandle) -> Option<Notice> {
    match app.state::<AppState>().status() {
        AppStatus::Unavailable(failure) => Some(Notice::from(failure)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf05_maps_notices_to_payload() {
        let rows = [
            (StartFailure::ModelMissing, r#"{"notice":"modelMissing"}"#),
            (StartFailure::Hotkey, r#"{"notice":"hotkeyUnavailable"}"#),
            (StartFailure::Other, r#"{"notice":"startFailed"}"#),
        ];

        for (failure, expected) in rows {
            let payload = NoticePayload {
                notice: Notice::from(failure),
            };
            assert_eq!(
                serde_json::to_string(&payload).expect("payload serializable"),
                expected,
                "{failure:?}"
            );
        }
        let payload = NoticePayload {
            notice: Notice::AlreadyRunning,
        };
        assert_eq!(
            serde_json::to_string(&payload).expect("payload serializable"),
            r#"{"notice":"alreadyRunning"}"#
        );
        // `startup_notice` devuelve solo el nombre.
        assert_eq!(
            serde_json::to_string(&Notice::ModelMissing).expect("aviso serializable"),
            r#""modelMissing""#
        );
    }
}
