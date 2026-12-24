import { listen } from "@tauri-apps/api/event";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  getSettings,
  setDictionary,
  setHotkey,
  setMicrophone,
  setMode,
  setModel,
  type DictationMode,
  type Replacement,
  type SettingsError,
  type SettingsPayload,
} from "../ipc/commands";
import { SETTINGS_CHANGED, type ModelName } from "../ipc/events";

/** Cuánto tarda un cambio antes de explicar que espera a un dictado. */
export const WAITING_MS = 500;

const ERROR_MESSAGES: Record<SettingsError, string> = {
  hotkeyInvalid: "Usa Ctrl, Alt o Win con otra tecla, o una tecla F1 a F24",
  hotkeyTaken: "Otra app ya usa ese atajo. Elige otro",
  modelMissing: "Ese modelo falta o está dañado. Descárgalo otra vez",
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
  /** Indica si el cambio quedó guardado. */
  changeHotkey: (hotkey: string) => Promise<boolean>;
  changeMode: (mode: DictationMode) => void;
  /** `null`: predeterminado del sistema. */
  changeMicrophone: (microphone: string | null) => void;
  /** Indica si el cambio quedó guardado. */
  changeModel: (model: ModelName) => Promise<boolean>;
  /** Indica si el cambio quedó guardado. */
  changeDictionary: (dictionary: Replacement[]) => Promise<boolean>;
}

/**
 * ViewModel de los ajustes (RF-07). Cada cambio se guarda y se aplica al instante. Si
 * falla, los controles vuelven a lo que quedó guardado. También muestra lo que cambian
 * otra ventana o la descarga de un modelo.
 */
export function useSettings(): SettingsView {
  const [settings, setSettings] = useState<SettingsPayload | null>(null);
  // Sube cada vez que hay que leer los ajustes del disco. En 0 todavía no se escucha.
  const [revision, setRevision] = useState(0);
  const [loadFailed, setLoadFailed] = useState(false);
  const [applying, setApplying] = useState(false);
  const [error, setError] = useState<SettingsView["error"]>(null);

  useEffect(() => {
    let active = true;
    const reload = () => {
      if (active) {
        setRevision((current) => current + 1);
      }
    };
    const listener = listen(SETTINGS_CHANGED, reload);
    // Lee después de empezar a escuchar, para no perder un cambio entre los dos.
    void listener.then(reload);
    return () => {
      active = false;
      void listener.then((unlisten) => {
        unlisten();
      });
    };
  }, []);

  useEffect(() => {
    // Durante un cambio propio se ve el valor nuevo. Lo que haya cambiado mientras
    // tanto se lee al terminar.
    if (revision === 0 || applying) {
      return;
    }
    let active = true;
    getSettings()
      .then((loaded) => {
        if (active) {
          setSettings(loaded);
          setLoadFailed(false);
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
  }, [revision, applying]);

  const waiting = useWaiting(applying);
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
    // Si falla una lectura posterior, se quedan los ajustes que ya se ven.
    loadFailed: loadFailed && settings === null,
    applying,
    waiting,
    error,
    changeHotkey: (hotkey) => apply("hotkey", hotkey, setHotkey),
    changeMode: (mode) => {
      void apply("mode", mode, setMode);
    },
    changeMicrophone: (microphone) => {
      void apply("microphone", microphone, setMicrophone);
    },
    changeModel: (model) => apply("model", model, setModel),
    changeDictionary: (dictionary) =>
      apply("dictionary", dictionary, setDictionary),
  };
}

function errorMessage(reason: unknown): string {
  return typeof reason === "string" && reason in ERROR_MESSAGES
    ? ERROR_MESSAGES[reason as SettingsError]
    : ERROR_MESSAGES.storage;
}

/** Indica si `applying` lleva más de `WAITING_MS`: el cambio espera a un dictado. */
export function useWaiting(applying: boolean): boolean {
  const [waiting, setWaiting] = useState(false);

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

  return waiting;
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
