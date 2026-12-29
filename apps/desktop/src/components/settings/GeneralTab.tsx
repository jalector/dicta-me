import type { DictationMode } from "../../ipc/commands";
import { useAutostart } from "../../viewmodels/useAutostart";
import type { SettingsView } from "../../viewmodels/useSettings";
import { useStartupNotice } from "../../viewmodels/useStartupNotice";
import { FieldMessage } from "./FieldMessage";
import { HotkeyField } from "./HotkeyField";

const MODES: readonly { mode: DictationMode; label: string }[] = [
  { mode: "hold", label: "Mantener para hablar" },
  { mode: "toggle", label: "Pulsar para empezar y terminar" },
];

/** Pestaña General: el atajo, el inicio con Windows (RF-07) y el modo de dictado (RF-10). */
export function GeneralTab({ view }: { view: SettingsView }) {
  const { settings, applying, changeMode } = view;
  const notice = useStartupNotice(applying);
  const autostart = useAutostart();

  if (settings === null) {
    return null;
  }
  return (
    <>
      <HotkeyField view={view} hotkey={settings.hotkey} notice={notice} />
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
      <fieldset className="settings-card settings-group">
        <legend>Inicio</legend>
        <label className="settings-choice">
          <input
            type="checkbox"
            checked={autostart.enabled ?? false}
            disabled={autostart.enabled === null}
            onChange={(event) => {
              autostart.change(event.target.checked);
            }}
          />
          Abrir dicta-me al iniciar Windows
        </label>
        {autostart.failed && (
          <p className="settings-hint settings-error" role="alert">
            No se pudo cambiar el inicio con Windows
          </p>
        )}
      </fieldset>
    </>
  );
}
