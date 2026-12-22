// Eventos que emite `src-tauri` y tipos de sus payloads. Repiten a mano el
// contrato de `apps/desktop/src-tauri/src/events.rs` y `notices.rs` (ADR 0017,
// ADR 0018 y ADR 0019).

/** La sesión cambió de estado. Payload: {@link StatePayload}. */
export const STATE_CHANGED = "session:state-changed";
/** La sesión guardó un texto en el historial. Payload: {@link HistoryPayload}. */
export const HISTORY_ADDED = "session:history-added";
/** Nivel del micrófono, 20 veces por segundo mientras graba. Payload: {@link AudioLevelPayload}. */
export const AUDIO_LEVEL = "audio:level";
/** Aviso de la app: arranque fallido o segunda copia. Payload: {@link NoticePayload}. */
export const APP_NOTICE = "app:notice";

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
  "modelMissing" | "hotkeyUnavailable" | "startFailed" | "alreadyRunning";

export interface NoticePayload {
  notice: NoticeName;
}
