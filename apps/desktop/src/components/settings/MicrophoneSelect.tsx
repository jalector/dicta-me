import { useMicrophones } from "../../viewmodels/useMicrophones";
import type { SettingsView } from "../../viewmodels/useSettings";
import { FieldMessage } from "./FieldMessage";

/** Valor de la opción «Predeterminado del sistema». Ningún micrófono se llama así. */
const SYSTEM_DEFAULT = "";

/**
 * Selector del micrófono con el que se dicta (RF-07). Lo usan la pestaña Audio y el
 * primer arranque.
 */
export function MicrophoneSelect({ view }: { view: SettingsView }) {
  const { settings, applying, changeMicrophone } = view;
  const { connected, failed } = useMicrophones();

  if (settings === null) {
    return null;
  }
  const chosen = settings.microphone;
  const listed = chosen === null || (connected?.includes(chosen) ?? false);
  // Sin la lista no se sabe si está conectado: se muestra solo su nombre.
  const missing = !listed && connected !== null;

  return (
    <fieldset className="settings-card settings-group" disabled={applying}>
      <label className="settings-label" htmlFor="microphone">
        Micrófono
      </label>
      <select
        id="microphone"
        className="settings-select"
        value={chosen ?? SYSTEM_DEFAULT}
        onChange={({ target }) => {
          changeMicrophone(
            target.value === SYSTEM_DEFAULT ? null : target.value,
          );
        }}
      >
        <option value={SYSTEM_DEFAULT}>Predeterminado del sistema</option>
        {connected?.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
        {!listed && (
          <option value={chosen}>
            {missing ? `${chosen} (no conectado)` : chosen}
          </option>
        )}
      </select>
      {missing && (
        <p className="settings-hint">
          Mientras tanto se usa el predeterminado del sistema
        </p>
      )}
      {failed && (
        <p className="settings-hint settings-error" role="alert">
          No se pudo leer la lista de micrófonos
        </p>
      )}
      <FieldMessage view={view} field="microphone" />
    </fieldset>
  );
}
