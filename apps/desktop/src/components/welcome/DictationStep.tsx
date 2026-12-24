import { useEffect, useId, useRef, useState } from "react";
import type { DictationMode, SettingsPayload } from "../../ipc/commands";
import { hotkeyLabel } from "../../viewmodels/hotkeyCapture";
import type { SettingsView } from "../../viewmodels/useSettings";
import { useStartupNotice } from "../../viewmodels/useStartupNotice";
import { HotkeyField } from "../settings/HotkeyField";

const WAITING = "Podrás dictar en cuanto termine la descarga";
const DONE =
  "¡Listo! Funciona igual en cualquier app: pon el cursor donde quieras escribir y usa el atajo";

const INSTRUCTIONS: Record<DictationMode, (hotkey: string) => string> = {
  hold: (hotkey) =>
    `Mantén ${hotkey}, di «Hola, este es mi primer dictado» y suelta`,
  toggle: (hotkey) =>
    `Pulsa ${hotkey}, di «Hola, este es mi primer dictado» y pulsa otra vez`,
};

interface DictationStepProps {
  view: SettingsView;
  settings: SettingsPayload;
  /** El modelo ya está descargado y aplicado. */
  modelReady: boolean;
  onFinish: () => void;
}

/**
 * Paso 3 del primer arranque: dictar en un cuadro de texto (RF-08). El texto llega por
 * el camino real, con el atajo, la transcripción y Ctrl+V. Se puede terminar sin dictar.
 */
export function DictationStep({
  view,
  settings,
  modelReady,
  onFinish,
}: DictationStepProps) {
  const notice = useStartupNotice(view.applying);
  const [done, setDone] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  const id = useId();

  // El dictado se pega donde está el foco.
  const focusBox = () => box.current?.focus();
  useEffect(() => {
    focusBox();
  }, []);

  let status: string | null = null;
  if (done) {
    status = DONE;
  } else if (!modelReady) {
    status = WAITING;
  } else if (notice === null) {
    status = INSTRUCTIONS[settings.mode](hotkeyLabel(settings.hotkey));
  }

  return (
    <div className="welcome-step">
      <h1 id={`${id}-title`} className="welcome-title">
        Haz tu primer dictado
      </h1>
      <HotkeyField
        view={view}
        hotkey={settings.hotkey}
        notice={notice}
        onSaved={focusBox}
      />
      {notice === "startFailed" && (
        <p className="settings-hint settings-error" role="alert">
          Sin dictado: no se pudo iniciar
        </p>
      )}
      <p id={`${id}-status`} className="welcome-status" role="status">
        {status}
      </p>
      <textarea
        ref={box}
        className="settings-input welcome-box"
        rows={3}
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-status`}
        // El dictado llega con Ctrl+V: escribir a mano no cuenta.
        onPaste={() => {
          setDone(true);
        }}
      />
      <p className="settings-hint">
        dicta-me sigue abierto en los iconos junto al reloj. Ahí están los
        ajustes y el historial
      </p>
      <div className="welcome-actions">
        <button
          type="button"
          className="settings-button welcome-primary"
          onClick={onFinish}
        >
          Terminar
        </button>
      </div>
    </div>
  );
}
