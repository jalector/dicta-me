import { useState } from "react";
import type { Replacement } from "../ipc/commands";
import { parseDraft, showLineBreaks, type DraftErrors } from "./dictionaryForm";
import type { SettingsView } from "./useSettings";

export interface DictionaryView {
  entries: Replacement[];
  /** Posición de la entrada que se edita. */
  editing: number | null;
  /** Dónde va el error del último cambio: junto a esa entrada o al formulario. */
  changed: number | "new";
  /** Cuántas entradas se agregaron. Cambia para vaciar el formulario. */
  added: number;
  edit: (index: number | null) => void;
  add: (replacement: Replacement) => void;
  save: (index: number, replacement: Replacement) => void;
  remove: (index: number) => void;
}

/** ViewModel de la lista del diccionario (RF-11). */
export function useDictionary({
  settings,
  changeDictionary,
}: SettingsView): DictionaryView {
  const [editing, setEditing] = useState<number | null>(null);
  const [changed, setChanged] = useState<number | "new">("new");
  const [added, setAdded] = useState(0);
  const entries = settings?.dictionary ?? [];

  // Si el cambio no se guardó, el formulario conserva lo escrito.
  const change = async (
    target: number | "new",
    dictionary: Replacement[],
    onSaved: () => void,
  ) => {
    setChanged(target);
    if (await changeDictionary(dictionary)) {
      onSaved();
    }
  };

  return {
    entries,
    editing,
    changed,
    added,
    edit: setEditing,
    add: (replacement) => {
      void change("new", [...entries, replacement], () => {
        setAdded((count) => count + 1);
      });
    },
    save: (index, replacement) => {
      const dictionary = entries.map((entry, i) =>
        i === index ? replacement : entry,
      );
      void change(index, dictionary, () => {
        setEditing(null);
      });
    },
    remove: (index) => {
      const dictionary = entries.filter((_, i) => i !== index);
      void change(index, dictionary, () => {
        // La entrada ya no está: un aviso, como `startFailed`, va arriba.
        setChanged("new");
      });
    },
  };
}

export interface ReplacementFormView {
  draft: Replacement;
  errors: DraftErrors;
  /** Cambia un campo y quita su error. */
  change: (field: keyof Replacement, value: string) => void;
  /** Envía el reemplazo, o devuelve el primer campo con error. */
  submit: () => keyof Replacement | null;
}

/** ViewModel del formulario para agregar o editar un reemplazo (RF-11). */
export function useReplacementForm(
  initial: Replacement,
  others: readonly Replacement[],
  onSubmit: (replacement: Replacement) => void,
): ReplacementFormView {
  const [draft, setDraft] = useState<Replacement>({
    from: initial.from,
    to: showLineBreaks(initial.to),
  });
  // Los errores salen de la lista actual: borrar la frase repetida quita el suyo.
  const [visible, setVisible] = useState({ from: false, to: false });
  const result = parseDraft(draft, others);
  const errors = result.ok ? {} : result.errors;

  return {
    draft,
    errors: {
      from: visible.from ? errors.from : undefined,
      to: visible.to ? errors.to : undefined,
    },
    change: (field, value) => {
      setDraft({ ...draft, [field]: value });
      setVisible({ ...visible, [field]: false });
    },
    submit: () => {
      setVisible({ from: !result.ok, to: !result.ok });
      if (result.ok) {
        onSubmit(result.replacement);
        return null;
      }
      return result.errors.from === undefined ? "to" : "from";
    },
  };
}
