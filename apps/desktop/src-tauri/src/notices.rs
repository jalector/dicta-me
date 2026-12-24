//! Avisos de la app para la píldora (RF-05): el dictado no pudo arrancar, ya había
//! una copia abierta o terminó la descarga de un modelo. Ver ADR 0019, ADR 0020 y
//! ADR 0024.
//!
//! La app no tiene ventana principal, así que la píldora muestra el aviso unos
//! segundos y la bandeja conserva el motivo. El detalle del error, como la ruta del
//! modelo, sigue saliendo en stderr.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::events::emit_logged;
use crate::pill::PILL_LABEL;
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
    /// Terminó la descarga de un modelo y ya se puede dictar. No es un error.
    ModelReady,
    DownloadFailed,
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

/// Emite el aviso solo si no hay ninguna ventana abierta además de la píldora. Con una
/// abierta, la barra de la descarga ya lo dice.
pub fn emit_without_windows(app: &AppHandle, notice: Notice) {
    if only_pill(app.webview_windows().keys().map(String::as_str)) {
        emit_notice(app, notice);
    }
}

fn only_pill<'a>(mut windows: impl Iterator<Item = &'a str>) -> bool {
    windows.all(|label| label == PILL_LABEL)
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
    use crate::settings_window::SETTINGS_LABEL;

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
        let rows = [
            (Notice::AlreadyRunning, r#"{"notice":"alreadyRunning"}"#),
            (Notice::ModelReady, r#"{"notice":"modelReady"}"#),
            (Notice::DownloadFailed, r#"{"notice":"downloadFailed"}"#),
        ];
        for (notice, expected) in rows {
            assert_eq!(
                serde_json::to_string(&NoticePayload { notice }).expect("payload serializable"),
                expected
            );
        }
        // `startup_notice` devuelve solo el nombre.
        assert_eq!(
            serde_json::to_string(&Notice::ModelMissing).expect("aviso serializable"),
            r#""modelMissing""#
        );
    }

    #[test]
    fn rf08_notifies_only_without_open_windows() {
        // La ventana de la píldora existe siempre, aunque esté oculta.
        assert!(only_pill([PILL_LABEL].into_iter()));
        assert!(!only_pill([PILL_LABEL, SETTINGS_LABEL].into_iter()));
    }
}
