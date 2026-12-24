//! Comandos de la pestaña Historial (RF-09): leer los textos dictados y copiarlos.
//!
//! La interfaz nunca toca el disco ni el portapapeles: lo hace aquí, con los
//! adaptadores. No pasan por un puerto nuevo del núcleo, porque la sesión no los
//! necesita (ADR 0023).

use dicta_adapters::clipboard::{ArboardClipboard, ClipboardBackend, ClipboardContent};
use dicta_adapters::storage::{HISTORY_LIMIT, JsonHistoryRepository};
use dicta_core::error::CoreError;
use dicta_core::ports::HistoryRepository;
use tauri::{AppHandle, Manager};

use crate::events::HistoryPayload;

/// Los últimos textos dictados, el más reciente primero.
///
/// `async` lo saca del hilo principal: lee el disco. El detalle de un error solo sale
/// en stderr; la interfaz muestra su propio texto.
#[tauri::command(async)]
pub fn recent_history(app: AppHandle) -> Result<Vec<HistoryPayload>, ()> {
    let data_dir = app.path().app_data_dir().map_err(|e| report(&e))?;
    recent(&JsonHistoryRepository::new(&data_dir)).map_err(|e| report(&e))
}

/// Deja `text` en el portapapeles.
#[tauri::command(async)]
pub fn copy_text(text: String) -> Result<(), ()> {
    ArboardClipboard
        .write(&ClipboardContent::Text(text))
        .map_err(|e| report(&e))
}

fn recent(repository: &dyn HistoryRepository) -> Result<Vec<HistoryPayload>, CoreError> {
    let entries = repository.recent(HISTORY_LIMIT)?;
    Ok(entries.into_iter().map(HistoryPayload::from).collect())
}

fn report(error: &dyn std::fmt::Display) {
    eprintln!("dicta-me: {error}");
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use dicta_core::model::HistoryEntry;

    use super::*;

    /// Historial con 25 textos, el más reciente primero.
    struct LongHistory;

    impl HistoryRepository for LongHistory {
        fn append(&self, _entry: HistoryEntry) -> Result<(), CoreError> {
            unreachable!("la ventana solo lee el historial")
        }

        fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, CoreError> {
            Ok((0..25)
                .rev()
                .map(|n| HistoryEntry {
                    text: format!("texto {n}"),
                    created_at: UNIX_EPOCH + Duration::from_millis(n),
                })
                .take(limit)
                .collect())
        }
    }

    #[test]
    fn rf09_history_payload_keeps_order_and_limit() {
        let payloads = recent(&LongHistory).expect("historial");

        assert_eq!(payloads.len(), 20);
        let expected: Vec<HistoryPayload> = (5..25)
            .rev()
            .map(|n| HistoryPayload {
                text: format!("texto {n}"),
                created_at: n,
            })
            .collect();
        assert_eq!(payloads, expected);
    }
}
