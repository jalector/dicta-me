// Comandos de Tauri de los ajustes y del primer arranque, y tipos de sus respuestas. Repiten a
// mano el contrato de `autostart.rs`, `downloads.rs`, `history.rs`, `mic_test.rs`, `notices.rs` y
// `settings.rs`, en `apps/desktop/src-tauri/src` (ADR 0022 a ADR 0025 y ADR 0031).
import { invoke } from "@tauri-apps/api/core";
import type {
  DownloadPayload,
  HistoryPayload,
  ModelName,
  NoticeName,
} from "./events";

export type DictationMode = "hold" | "toggle";

export interface Replacement {
  from: string;
  to: string;
}

export interface SettingsPayload {
  /** Por ejemplo `"Ctrl+Alt+Space"`. */
  hotkey: string;
  mode: DictationMode;
  /** `null`: micrófono predeterminado del sistema. */
  microphone: string | null;
  model: ModelName;
  dictionary: Replacement[];
}

/** Con qué rechazan los comandos `set_*`. */
export type SettingsError =
  "hotkeyInvalid" | "hotkeyTaken" | "modelMissing" | "storage" | "startFailed";

export interface ModelInfo {
  name: ModelName;
  /** Bytes del modelo de voz. */
  size: number;
  /** El modelo y el VAD están completos. */
  installed: boolean;
  /** Bytes de una descarga a medias del modelo de voz. */
  partial: number;
}

export interface ModelsPayload {
  models: ModelInfo[];
  download: DownloadPayload;
}

/** Ajustes guardados (RF-07). */
export function getSettings(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("get_settings");
}

/** Guarda y aplica el atajo. Espera a que termine un dictado en curso. */
export function setHotkey(hotkey: string): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("set_hotkey", { hotkey });
}

/** Guarda y aplica el modo (RF-10). Espera a que termine un dictado en curso. */
export function setMode(mode: DictationMode): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("set_mode", { mode });
}

/**
 * Guarda y aplica el micrófono; `null` es el predeterminado del sistema. Espera a que
 * termine un dictado en curso.
 */
export function setMicrophone(
  microphone: string | null,
): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("set_microphone", { microphone });
}

/**
 * Cambia a un modelo ya descargado (RF-07). Espera a que termine un dictado en curso.
 */
export function setModel(model: ModelName): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("set_model", { model });
}

/**
 * Guarda y aplica el diccionario completo (RF-11). Espera a que termine un dictado en
 * curso.
 */
export function setDictionary(
  dictionary: Replacement[],
): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("set_dictionary", { dictionary });
}

/** Nombres de los micrófonos conectados, sin repetir. */
export function listMicrophones(): Promise<string[]> {
  return invoke<string[]>("list_microphones");
}

/** Indica si Windows abre dicta-me al iniciar (RF-07). Rechaza si no se puede leer. */
export function getAutostart(): Promise<boolean> {
  return invoke<boolean>("get_autostart");
}

/**
 * Activa o quita el inicio con Windows, y devuelve lo que quedó. No reinicia el dictado.
 * Rechaza si Windows no lo permite.
 */
export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_autostart", { enabled });
}

/** Los dos modelos y la descarga en curso (RF-07, RF-08). */
export function getModels(): Promise<ModelsPayload> {
  return invoke<ModelsPayload>("get_models");
}

/**
 * Descarga lo que falte para `model` y cambia a él al terminar (RF-08). El avance llega
 * con `model:download`. No hace nada si ya hay una descarga en curso.
 */
export function startDownload(model: ModelName): Promise<void> {
  return invoke("start_download", { model });
}

/** Cancela la descarga y conserva lo descargado. */
export function cancelDownload(): Promise<void> {
  return invoke("cancel_download");
}

/**
 * Abre el micrófono de la prueba, y su nivel llega con `microphone:level` (RF-08).
 * Sustituye a la prueba anterior. `null` es el predeterminado del sistema.
 */
export function startMicTest(microphone: string | null): Promise<void> {
  return invoke("start_mic_test", { microphone });
}

/** Cierra el micrófono de la prueba. */
export function stopMicTest(): Promise<void> {
  return invoke("stop_mic_test");
}

/** Por qué no hay dictado, o `null` si funciona o todavía arranca. */
export function startupNotice(): Promise<NoticeName | null> {
  return invoke<NoticeName | null>("startup_notice");
}

/** Cierra la ventana de primer arranque. Una descarga en curso sigue (RF-08). */
export function closeWelcome(): Promise<void> {
  return invoke("close_welcome");
}

/** Los últimos 20 textos dictados, el más reciente primero (RF-09). */
export function recentHistory(): Promise<HistoryPayload[]> {
  return invoke<HistoryPayload[]>("recent_history");
}

/** Deja `text` en el portapapeles. */
export function copyText(text: string): Promise<void> {
  return invoke("copy_text", { text });
}
