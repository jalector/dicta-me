import type { KeyboardEvent } from "react";
import type { NoticeName } from "../../ipc/events";
import { hotkeyLabel } from "../../viewmodels/hotkeyCapture";
import { useHotkeyCapture } from "../../viewmodels/useHotkeyCapture";
import type { SettingsView } from "../../viewmodels/useSettings";
import { FieldMessage } from "./FieldMessage";

interface HotkeyFieldProps {
  view: SettingsView;
  hotkey: string;
  /** Motivo por el que no hay dictado, de `useStartupNotice`. */
  notice: NoticeName | null;
  /** El atajo nuevo quedó guardado. */
  onSaved?: () => void;
}

/**
 * El atajo para dictar y cómo cambiarlo (RF-07). Lo usan la pestaña General y el primer
 * arranque.
 */
export function HotkeyField({
  view,
  hotkey,
  notice,
  onSaved,
}: HotkeyFieldProps) {
  const capture = useHotkeyCapture((chosen) => {
    void view.changeHotkey(chosen).then((saved) => {
      if (saved) {
        onSaved?.();
      }
    });
  });
  const capturing = capture.label !== null;
  const busy = notice === "hotkeyUnavailable";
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
