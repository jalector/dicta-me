import { useEffect, useId, useRef } from "react";
import type { Replacement } from "../../ipc/commands";
import { showLineBreaks } from "../../viewmodels/dictionaryForm";
import { useDictionary } from "../../viewmodels/useDictionary";
import type { SettingsView } from "../../viewmodels/useSettings";
import { FieldMessage } from "./FieldMessage";
import { ReplacementForm } from "./ReplacementForm";

/** Pestaña Diccionario (RF-11): agregar, editar y borrar reemplazos. */
export function DictionaryTab({ view }: { view: SettingsView }) {
  const dictionary = useDictionary(view);
  const { entries, editing, changed, added } = dictionary;

  if (view.settings === null) {
    return null;
  }
  return (
    <>
      <fieldset
        className="settings-card settings-group"
        disabled={view.applying}
      >
        <legend>Agregar un reemplazo</legend>
        {/* Al agregar, la clave cambia: el formulario queda vacío y con el cursor. */}
        <ReplacementForm
          key={added}
          others={entries}
          submitLabel="Agregar"
          autoFocus={added > 0}
          onSubmit={dictionary.add}
        />
        {changed === "new" && <FieldMessage view={view} field="dictionary" />}
      </fieldset>
      {entries.length === 0 && (
        <p className="settings-empty">
          Todavía no hay reemplazos. Por ejemplo: «punto y aparte» por un salto
          de línea, o «dicta mi» por «dicta-me»
        </p>
      )}
      <ul className="settings-list">
        {entries.map((entry, index) => (
          <li key={index}>
            <fieldset
              className="settings-card settings-group"
              disabled={
                view.applying || (editing !== null && editing !== index)
              }
            >
              <DictionaryItem
                entry={entry}
                others={entries.filter((_, i) => i !== index)}
                editing={editing === index}
                onEdit={() => {
                  dictionary.edit(index);
                }}
                onCancel={() => {
                  dictionary.edit(null);
                }}
                onSave={(replacement) => {
                  dictionary.save(index, replacement);
                }}
                onRemove={() => {
                  dictionary.remove(index);
                }}
              />
              {changed === index && (
                <FieldMessage view={view} field="dictionary" />
              )}
            </fieldset>
          </li>
        ))}
      </ul>
    </>
  );
}

interface DictionaryItemProps {
  entry: Replacement;
  others: readonly Replacement[];
  editing: boolean;
  onEdit: () => void;
  onCancel: () => void;
  onSave: (replacement: Replacement) => void;
  onRemove: () => void;
}

function DictionaryItem({
  entry,
  others,
  editing,
  onEdit,
  onCancel,
  onSave,
  onRemove,
}: DictionaryItemProps) {
  const textId = useId();
  const editButton = useRef<HTMLButtonElement>(null);
  const wasEditing = useRef(editing);

  // Al cerrar el formulario, el foco vuelve al botón que lo abrió.
  useEffect(() => {
    if (wasEditing.current && !editing) {
      editButton.current?.focus();
    }
    wasEditing.current = editing;
  }, [editing]);

  if (editing) {
    return (
      <ReplacementForm
        initial={entry}
        others={others}
        submitLabel="Guardar"
        autoFocus
        onSubmit={onSave}
        onCancel={onCancel}
      />
    );
  }
  return (
    <div className="settings-row">
      <p id={textId} className="dictionary-text">
        {entry.from} <span className="dictionary-arrow">→</span>{" "}
        {showLineBreaks(entry.to)}
      </p>
      <button
        ref={editButton}
        type="button"
        className="settings-button"
        aria-describedby={textId}
        onClick={onEdit}
      >
        Editar
      </button>
      <button
        type="button"
        className="settings-button"
        aria-describedby={textId}
        onClick={onRemove}
      >
        Borrar
      </button>
    </div>
  );
}
