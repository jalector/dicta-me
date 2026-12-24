import type { KeyboardEvent } from "react";
import type { DictationMode } from "../../ipc/commands";
import { hotkeyLabel } from "../../viewmodels/hotkeyCapture";
import { useBusyHotkey } from "../../viewmodels/useBusyHotkey";
import { useHotkeyCapture } from "../../viewmodels/useHotkeyCapture";
import type { SettingsView } from "../../viewmodels/useSettings";
import { FieldMessage } from "./FieldMessage";

const MODES: readonly { mode: DictationMode; label: string }[] = [
  { mode: "hold", label: "Mantener para hablar" },
  { mode: "toggle", label: "Pulsar para empezar y terminar" },
];

/** Pestaña General: el atajo (RF-07) y el modo de dictado (RF-10). */
export function GeneralTab({ view }: { view: SettingsView }) {
  const { settings, applying, changeMode } = view;

  if (settings === null) {
    return null;
  }
  return (
    <>
      <HotkeyField view={view} hotkey={settings.hotkey} />
      <fieldset className="settings-card settings-group" disabled={applying}>
        <legend>Modo</legend>
        {MODES.map(({ mode, label }) => (
          <label key={mode} className="settings-choice">
            <input
              type="radio"
              name="mode"
              checked={settings.mode === mode}
              onChange={() => {
                changeMode(mode);
              }}
            />
            {label}
          </label>
        ))}
        <FieldMessage view={view} field="mode" />
      </fieldset>
    </>
  );
}

function HotkeyField({ view, hotkey }: { view: SettingsView; hotkey: string }) {
  const capture = useHotkeyCapture(view.changeHotkey);
  const capturing = capture.label !== null;
  const busy = useBusyHotkey(view.applying);
  const failed = view.error?.field === "hotkey";

  const onKey = (event: KeyboardEvent) => {
    if (!capturing) {
      return;
    }
    // Sin esto, Espacio pulsaría el botón y F5 recargaría la ventana.
    event.preventDefault();
    capture.onKey(event);
  };

  return (
    <fieldset className="settings-card settings-group" disabled={view.applying}>
      <legend>Atajo para dictar</legend>
      <div className="settings-row">
        <kbd className="settings-hotkey" aria-live="polite">
          {capture.label ?? hotkeyLabel(hotkey)}
        </kbd>
        <button
          type="button"
          className="settings-button"
          onClick={capturing ? capture.cancel : capture.start}
          onKeyDown={onKey}
          onKeyUp={onKey}
          onBlur={capture.cancel}
        >
          {capturing ? "Cancelar" : "Cambiar"}
        </button>
      </div>
      {capturing ? (
        <p className="settings-hint">Pulsa el nuevo atajo. Esc para cancelar</p>
      ) : (
        <FieldMessage view={view} field="hotkey" />
      )}
      {busy && !capturing && !failed && (
        <p className="settings-hint settings-error" role="alert">
          Otra app usa este atajo. Elige otro para poder dictar
        </p>
      )}
    </fieldset>
  );
}
