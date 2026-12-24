// Comandos de Tauri de la ventana de ajustes y tipos de sus respuestas. Repiten a
// mano el contrato de `apps/desktop/src-tauri/src/history.rs` (ADR 0023).
import { invoke } from "@tauri-apps/api/core";
import type { HistoryPayload } from "./events";

/** Los últimos 20 textos dictados, el más reciente primero (RF-09). */
export function recentHistory(): Promise<HistoryPayload[]> {
  return invoke<HistoryPayload[]>("recent_history");
}

/** Deja `text` en el portapapeles. */
export function copyText(text: string): Promise<void> {
  return invoke("copy_text", { text });
}
