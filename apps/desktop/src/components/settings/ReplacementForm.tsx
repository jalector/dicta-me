import { useId, useRef, type ReactNode, type RefObject } from "react";
import type { Replacement } from "../../ipc/commands";
import { LINE_BREAK } from "../../viewmodels/dictionaryForm";
import { useReplacementForm } from "../../viewmodels/useDictionary";

const EMPTY: Replacement = { from: "", to: "" };

interface ReplacementFormProps {
  /** Entrada que se edita. Sin ella, el formulario agrega una nueva. */
  initial?: Replacement;
  /** Las demás entradas, para no repetir una frase. */
  others: readonly Replacement[];
  submitLabel: string;
  autoFocus: boolean;
  onSubmit: (replacement: Replacement) => void;
  onCancel?: () => void;
}

/** Formulario para agregar o editar un reemplazo (RF-11). */
export function ReplacementForm({
  initial = EMPTY,
  others,
  submitLabel,
  autoFocus,
  onSubmit,
  onCancel,
}: ReplacementFormProps) {
  const form = useReplacementForm(initial, others, onSubmit);
  const from = useRef<HTMLInputElement>(null);
  const to = useRef<HTMLInputElement>(null);

  const insertLineBreak = () => {
    const input = to.current;
    if (input === null) {
      return;
    }
    const end = input.value.length;
    // Reemplaza lo seleccionado y deja el cursor después del salto.
    input.setRangeText(
      LINE_BREAK,
      input.selectionStart ?? end,
      input.selectionEnd ?? end,
      "end",
    );
    input.focus();
    form.change("to", input.value);
  };

  return (
    <form
      className="dictionary-form"
      onSubmit={(event) => {
        event.preventDefault();
        const invalid = form.submit();
        if (invalid !== null) {
          (invalid === "from" ? from : to).current?.focus();
        }
      }}
    >
      <TextField
        label="Palabra o frase"
        value={form.draft.from}
        error={form.errors.from}
        inputRef={from}
        autoFocus={autoFocus}
        onChange={(value) => {
          form.change("from", value);
        }}
      />
      <TextField
        label="Reemplazar por"
        value={form.draft.to}
        error={form.errors.to}
        inputRef={to}
        onChange={(value) => {
          form.change("to", value);
        }}
      >
        <button
          type="button"
          className="settings-button"
          onClick={insertLineBreak}
        >
          Salto de línea
        </button>
      </TextField>
      <div className="dictionary-actions">
        <button type="submit" className="settings-button">
          {submitLabel}
        </button>
        {onCancel && (
          <button type="button" className="settings-button" onClick={onCancel}>
            Cancelar
          </button>
        )}
      </div>
    </form>
  );
}

interface TextFieldProps {
  label: string;
  value: string;
  error: string | undefined;
  inputRef: RefObject<HTMLInputElement | null>;
  autoFocus?: boolean;
  onChange: (value: string) => void;
  /** Botón junto al campo. */
  children?: ReactNode;
}

function TextField({
  label,
  value,
  error,
  inputRef,
  autoFocus,
  onChange,
  children,
}: TextFieldProps) {
  const id = useId();
  const errorId = `${id}-error`;

  return (
    <div className="dictionary-field">
      <label htmlFor={id}>{label}</label>
      <div className="settings-row">
        <input
          ref={inputRef}
          id={id}
          type="text"
          className="settings-input"
          autoComplete="off"
          spellCheck={false}
          // Se abre porque la persona lo pidió: el cursor ya queda en el campo.
          autoFocus={autoFocus}
          value={value}
          aria-invalid={error !== undefined}
          aria-describedby={error === undefined ? undefined : errorId}
          onChange={({ target }) => {
            onChange(target.value);
          }}
        />
        {children}
      </div>
      {error !== undefined && (
        <p id={errorId} className="settings-hint settings-error">
          {error}
        </p>
      )}
    </div>
  );
}
