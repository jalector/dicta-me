import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  getSettings,
  setDictionary,
  setHotkey,
  setMicrophone,
  setMode,
  type DictationMode,
  type Replacement,
  type SettingsError,
  type SettingsPayload,
} from "../ipc/commands";

/** Cuánto tarda un cambio antes de explicar que espera a un dictado. */
export const WAITING_MS = 500;

const ERROR_MESSAGES: Record<SettingsError, string> = {
  hotkeyInvalid: "Usa Ctrl, Alt o Win con otra tecla, o una tecla F1 a F24",
  hotkeyTaken: "Otra app ya usa ese atajo. Elige otro",
  storage: "No se pudieron guardar los ajustes",
  startFailed: "El cambio se guardó, pero el dictado no pudo iniciar",
};

export type SettingsField = keyof SettingsPayload;

export interface SettingsView {
  /** Con el cambio en curso ya puesto. `null` mientras se leen por primera vez. */
  settings: SettingsPayload | null;
  /** No se pudieron leer los ajustes. */
  loadFailed: boolean;
  /** Hay un cambio en curso: los controles que guardan se desactivan. */
  applying: boolean;
  /** El cambio en curso lleva más de `WAITING_MS`: espera a un dictado. */
  waiting: boolean;
  /** Último cambio que falló, con su texto en español. */
  error: { field: SettingsField; message: string } | null;
  changeHotkey: (hotkey: string) => void;
  changeMode: (mode: DictationMode) => void;
  /** `null`: predeterminado del sistema. */
  changeMicrophone: (microphone: string | null) => void;
  /** Indica si el cambio quedó guardado. */
  changeDictionary: (dictionary: Replacement[]) => Promise<boolean>;
}

/**
 * ViewModel de los ajustes (RF-07). Cada cambio se guarda y se aplica al instante. Si
 * falla, los controles vuelven a lo que quedó guardado.
 */
export function useSettings(): SettingsView {
  const [settings, setSettings] = useState<SettingsPayload | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [applying, setApplying] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<SettingsView["error"]>(null);

  useEffect(() => {
    let active = true;
    getSettings()
      .then((loaded) => {
        if (active) {
          setSettings(loaded);
        }
      })
      .catch(() => {
        if (active) {
          setLoadFailed(true);
        }
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!applying) {
      return;
    }
    const timer = setTimeout(() => {
      setWaiting(true);
    }, WAITING_MS);
    return () => {
      clearTimeout(timer);
      setWaiting(false);
    };
  }, [applying]);

  useKeepFocus(applying);

  // Devuelve si el cambio quedó guardado.
  const apply = async <Field extends SettingsField>(
    field: Field,
    value: SettingsPayload[Field],
    save: (value: SettingsPayload[Field]) => Promise<SettingsPayload>,
  ): Promise<boolean> => {
    if (settings === null || applying) {
      return false;
    }
    setApplying(true);
    setError(null);
    setSettings({ ...settings, [field]: value });
    try {
      setSettings(await save(value));
      return true;
    } catch (reason) {
      setError({ field, message: errorMessage(reason) });
      // Con `startFailed` el cambio sí se guardó: decide el disco.
      setSettings(await getSettings().catch(() => settings));
      return reason === "startFailed";
    } finally {
      setApplying(false);
    }
  };

  return {
    settings,
    loadFailed,
    applying,
    waiting,
    error,
    changeHotkey: (hotkey) => {
      void apply("hotkey", hotkey, setHotkey);
    },
    changeMode: (mode) => {
      void apply("mode", mode, setMode);
    },
    changeMicrophone: (microphone) => {
      void apply("microphone", microphone, setMicrophone);
    },
    changeDictionary: (dictionary) =>
      apply("dictionary", dictionary, setDictionary),
  };
}

function errorMessage(reason: unknown): string {
  return typeof reason === "string" && reason in ERROR_MESSAGES
    ? ERROR_MESSAGES[reason as SettingsError]
    : ERROR_MESSAGES.storage;
}

/**
 * Un control desactivado pierde el foco. Se lo devuelve al terminar el cambio, para
 * que se pueda seguir con el teclado, salvo que la persona ya esté en otro lado.
 */
function useKeepFocus(applying: boolean) {
  const focused = useRef<Element | null>(null);

  useLayoutEffect(() => {
    if (applying) {
      focused.current = document.activeElement;
      return;
    }
    const previous = focused.current;
    focused.current = null;
    if (
      previous instanceof HTMLElement &&
      previous.isConnected &&
      document.activeElement === document.body
    ) {
      previous.focus();
    }
  }, [applying]);
}
