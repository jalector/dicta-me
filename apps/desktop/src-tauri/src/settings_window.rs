//! Ventana de ajustes e historial (RF-07, RF-09). Ver ADR 0023.

use serde::Serialize;
use tauri::AppHandle;

use crate::events::emit_logged;
use crate::window::AppWindow;

pub const SETTINGS_LABEL: &str = "settings";
/// La ventana ya estaba abierta y debe cambiar de pestaña. Payload: [`OpenTabPayload`].
pub const OPEN_TAB: &str = "settings:open-tab";

static WINDOW: AppWindow = AppWindow {
    label: SETTINGS_LABEL,
    size: (720.0, 560.0),
    min_size: (600.0, 440.0),
};

/// Pestaña que se puede abrir desde fuera de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsTab {
    General,
    History,
}

impl SettingsTab {
    /// Página de una ventana nueva, con su pestaña inicial.
    fn page(self) -> &'static str {
        match self {
            Self::General => "index.html?tab=general",
            Self::History => "index.html?tab=history",
        }
    }
}

/// Payload de [`OPEN_TAB`], por ejemplo `{ "tab": "history" }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OpenTabPayload {
    pub tab: SettingsTab,
}

/// Abre la ventana, o la enfoca si ya está abierta. Con `None`, una ventana abierta
/// no cambia de pestaña y una nueva empieza en General.
pub fn open(app: &AppHandle, tab: Option<SettingsTab>) {
    let page = tab.unwrap_or(SettingsTab::General).page();
    WINDOW.open(app, page, move |app| {
        if let Some(tab) = tab {
            emit_logged(app, OPEN_TAB, OpenTabPayload { tab });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf07_maps_tabs_to_page_and_payload() {
        let rows = [
            (
                SettingsTab::General,
                "index.html?tab=general",
                r#"{"tab":"general"}"#,
            ),
            (
                SettingsTab::History,
                "index.html?tab=history",
                r#"{"tab":"history"}"#,
            ),
        ];

        for (tab, page, payload) in rows {
            assert_eq!(tab.page(), page);
            assert_eq!(
                serde_json::to_string(&OpenTabPayload { tab }).expect("payload serializable"),
                payload
            );
        }
    }
}
