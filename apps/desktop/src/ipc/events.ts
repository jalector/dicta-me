// Eventos que emite `src-tauri` y tipos de sus payloads. Repiten a mano el
// contrato de `apps/desktop/src-tauri/src/events.rs`, `notices.rs` y
// `settings_window.rs` (ADR 0017, ADR 0018, ADR 0019 y ADR 0023), y el de
// `settings.rs` (ADR 0022), `downloads.rs` (ADR 0024) y `mic_test.rs` (ADR 0025).

/** La sesión cambió de estado. Payload: {@link StatePayload}. */
export const STATE_CHANGED = "session:state-changed";
/** La sesión guardó un texto en el historial. Payload: {@link HistoryPayload}. */
export const HISTORY_ADDED = "session:history-added";
/** Nivel del micrófono, 20 veces por segundo mientras graba. Payload: {@link AudioLevelPayload}. */
export const AUDIO_LEVEL = "audio:level";
/** Nivel del micrófono, 20 veces por segundo durante la prueba. Payload: {@link AudioLevelPayload}. */
export const MICROPHONE_LEVEL = "microphone:level";
/** Aviso de la app: arranque fallido, segunda copia o fin de una descarga. Payload: {@link NoticePayload}. */
export const APP_NOTICE = "app:notice";
/** La ventana de ajustes ya estaba abierta y debe cambiar de pestaña. Payload: {@link OpenTabPayload}. */
export const OPEN_TAB = "settings:open-tab";

/** Se guardó y se aplicó un ajuste, desde cualquier ventana. No lleva datos. */
export const SETTINGS_CHANGED = "settings:changed";
/** Avance o cambio de estado de la descarga de un modelo. Payload: {@link DownloadPayload}. */
export const MODEL_DOWNLOAD = "model:download";

export type SessionStateName =
  "idle" | "recording" | "transcribing" | "inserting" | "paused" | "error";

export type SessionErrorName =
  "microphone" | "noSpeech" | "transcription" | "paste";

/** `error` solo tiene valor cuando `state` es `"error"`. */
export type StatePayload =
  | { state: Exclude<SessionStateName, "error">; error: null }
  | { state: "error"; error: SessionErrorName };

export interface HistoryPayload {
  text: string;
  /** Milisegundos desde el 1 de enero de 1970 (UTC). */
  createdAt: number;
}

export interface AudioLevelPayload {
  /** De 0 a 1. */
  level: number;
}

/** Aviso de la app. El comando `startup_notice` devuelve uno de estos o `null`. */
export type NoticeName =
  | "cpuUnsupported"
  | "hotkeyUnavailable"
  | "startFailed"
  | "alreadyRunning"
  | "modelReady"
  | "downloadFailed";

export interface NoticePayload {
  notice: NoticeName;
}

/** Modelo de voz: rápido o preciso. */
export type ModelName = "fast" | "accurate";

export type DownloadErrorName = "network" | "storage" | "checksum";

/** En qué punto está la descarga. Los bytes suman todos los archivos que faltaban. */
export type DownloadPayload =
  | { state: "idle" }
  | {
      state: "downloading";
      model: ModelName;
      downloaded: number;
      total: number;
    }
  /** Los archivos ya están. La sesión se reinicia con el modelo nuevo. */
  | { state: "applying"; model: ModelName }
  | { state: "failed"; model: ModelName; error: DownloadErrorName };

/** Pestaña que la bandeja puede pedir. */
export type OpenTabName = "general" | "history";

export interface OpenTabPayload {
  tab: OpenTabName;
}
