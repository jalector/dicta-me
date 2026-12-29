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
    /// El procesador no es compatible (ADR 0029).
    CpuUnsupported,
    HotkeyUnavailable,
    StartFailed,
    /// Se abrió una segunda copia, que ya se cerró. No es un error.
    AlreadyRunning,
    /// Terminó la descarga de un modelo y ya se puede dictar. No es un error.
    ModelReady,
    DownloadFailed,
}

impl Notice {
    /// Aviso de un arranque fallido. Sin modelo no hay aviso: se abre la ventana de
    /// primer arranque (ADR 0025).
    pub fn for_failure(failure: StartFailure) -> Option<Self> {
        match failure {
            StartFailure::ModelMissing => None,
            StartFailure::UnsupportedCpu => Some(Self::CpuUnsupported),
            StartFailure::Hotkey => Some(Self::HotkeyUnavailable),
            StartFailure::Other => Some(Self::StartFailed),
        }
    }
}

/// Payload de [`APP_NOTICE`], por ejemplo `{ "notice": "startFailed" }`.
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

/// Aviso del arranque fallido, o `null` si el dictado arrancó, sigue arrancando o falta
/// el modelo.
///
/// La píldora, la pestaña General y el dictado de prueba lo piden al cargar, porque el
/// evento puede salir antes de que ellos escuchen.
#[tauri::command]
pub fn startup_notice(app: AppHandle) -> Option<Notice> {
    match app.state::<AppState>().status() {
        AppStatus::Unavailable(failure) => Notice::for_failure(failure),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::settings_window::SETTINGS_LABEL;
    use crate::welcome_window::WELCOME_LABEL;

    use super::*;

    #[test]
    fn rf05_maps_notices_to_payload() {
        let rows = [
            (Notice::CpuUnsupported, r#"{"notice":"cpuUnsupported"}"#),
            (
                Notice::HotkeyUnavailable,
                r#"{"notice":"hotkeyUnavailable"}"#,
            ),
            (Notice::StartFailed, r#"{"notice":"startFailed"}"#),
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
            serde_json::to_string(&Notice::StartFailed).expect("aviso serializable"),
            r#""startFailed""#
        );
    }

    #[test]
    fn rf08_missing_model_has_no_notice() {
        let rows = [
            (StartFailure::ModelMissing, None),
            (StartFailure::UnsupportedCpu, Some(Notice::CpuUnsupported)),
            (StartFailure::Hotkey, Some(Notice::HotkeyUnavailable)),
            (StartFailure::Other, Some(Notice::StartFailed)),
        ];

        for (failure, expected) in rows {
            assert_eq!(Notice::for_failure(failure), expected, "{failure:?}");
        }
    }

    #[test]
    fn rf08_notifies_only_without_open_windows() {
        // La ventana de la píldora existe siempre, aunque esté oculta.
        assert!(only_pill([PILL_LABEL].into_iter()));
        for window in [SETTINGS_LABEL, WELCOME_LABEL] {
            assert!(!only_pill([PILL_LABEL, window].into_iter()), "{window}");
        }
    }
}
