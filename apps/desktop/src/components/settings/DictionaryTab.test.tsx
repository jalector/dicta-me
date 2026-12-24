import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import type { Replacement, SettingsPayload } from "../../ipc/commands";
import { SettingsWindow } from "./SettingsWindow";

/** Ajustes en el disco. */
let saved: SettingsPayload;
/** Diccionarios que se enviaron a guardar, en orden. */
let changes: Replacement[][];
/** Error con el que falla el siguiente cambio. */
let failure: string | null;

beforeEach(() => {
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [
      { from: "punto y aparte", to: "\n" },
      { from: "dicta mi", to: "dicta-me" },
    ],
  };
  changes = [];
  failure = null;
  mockIPC(
    (cmd, payload) => {
      if (cmd === "get_settings") {
        return saved;
      }
      if (cmd === "set_dictionary") {
        const { dictionary } = payload as { dictionary: Replacement[] };
        changes.push(dictionary);
        // `startFailed` llega cuando el cambio ya se guardó.
        if (failure === null || failure === "startFailed") {
          saved = { ...saved, dictionary };
        }
        if (failure !== null) {
          // Los comandos de Tauri rechazan con el valor serializado, no con un Error.
          // eslint-disable-next-line @typescript-eslint/only-throw-error
          throw failure;
        }
        return saved;
      }
    },
    { shouldMockEvents: true },
  );
});

async function renderDictionary() {
  render(<SettingsWindow />);
  await settle(() => {
    fireEvent.click(screen.getByRole("tab", { name: "Diccionario" }));
  });
}

/** Deja responder a los comandos pendientes. */
async function settle(action: () => void) {
  await act(async () => {
    action();
    await Promise.resolve();
  });
  await act(async () => {});
}

/** Formulario de arriba, para agregar. */
function addForm(): HTMLElement {
  return screen.getByRole("group", { name: "Agregar un reemplazo" });
}

function items(): HTMLElement[] {
  return screen.queryAllByRole("listitem");
}

function texts() {
  return items().map((item) => item.querySelector("p")?.textContent);
}

function field(scope: HTMLElement, label: string): HTMLInputElement {
  return within(scope).getByLabelText(label);
}

function type(scope: HTMLElement, label: string, value: string) {
  fireEvent.change(field(scope, label), { target: { value } });
}

async function click(scope: HTMLElement, name: string) {
  await settle(() => {
    fireEvent.click(within(scope).getByRole("button", { name }));
  });
}

const FROM = "Palabra o frase";
const TO = "Reemplazar por";

describe("DictionaryTab", () => {
  it("rf11_adds_edits_and_deletes_replacements", async () => {
    await renderDictionary();
    expect(texts()).toEqual(["punto y aparte → ⏎", "dicta mi → dicta-me"]);

    // Una entrada nueva va al final, sin los espacios de los extremos.
    type(addForm(), FROM, "  hiper x ");
    type(addForm(), TO, " HyperX ");
    await click(addForm(), "Agregar");
    expect(texts()).toEqual([
      "punto y aparte → ⏎",
      "dicta mi → dicta-me",
      "hiper x → HyperX",
    ]);
    // El formulario queda listo para la siguiente.
    expect(field(addForm(), FROM)).toHaveValue("");
    expect(field(addForm(), TO)).toHaveValue("");
    expect(field(addForm(), FROM)).toHaveFocus();

    // Editar conserva la posición.
    await click(items()[1], "Editar");
    expect(field(items()[1], FROM)).toHaveValue("dicta mi");
    expect(field(items()[1], FROM)).toHaveFocus();
    type(items()[1], FROM, "dictame");
    await click(items()[1], "Guardar");
    expect(texts()).toEqual([
      "punto y aparte → ⏎",
      "dictame → dicta-me",
      "hiper x → HyperX",
    ]);
    expect(
      within(items()[1]).getByRole("button", { name: "Editar" }),
    ).toHaveFocus();

    await click(items()[0], "Borrar");
    expect(texts()).toEqual(["dictame → dicta-me", "hiper x → HyperX"]);
    expect(changes).toHaveLength(3);
    expect(changes[2]).toEqual([
      { from: "dictame", to: "dicta-me" },
      { from: "hiper x", to: "HyperX" },
    ]);
  });

  it("rf11_cancel_keeps_the_replacement", async () => {
    await renderDictionary();

    await click(items()[1], "Editar");
    type(items()[1], TO, "otra cosa");
    await click(items()[1], "Cancelar");

    expect(texts()).toEqual(["punto y aparte → ⏎", "dicta mi → dicta-me"]);
    expect(changes).toEqual([]);
  });

  it("rf11_line_break_button_inserts_at_the_cursor", async () => {
    await renderDictionary();
    type(addForm(), TO, "Hola,adiós");
    const to = field(addForm(), TO);
    to.setSelectionRange(5, 5);

    await click(addForm(), "Salto de línea");
    expect(to).toHaveValue("Hola,⏎adiós");
    expect(to).toHaveFocus();
    expect(to.selectionStart).toBe(6);

    // Con texto seleccionado, lo reemplaza.
    to.setSelectionRange(6, 11);
    await click(addForm(), "Salto de línea");
    expect(to).toHaveValue("Hola,⏎⏎");
  });

  it("rf11_converts_line_break_symbol_when_saving", async () => {
    saved.dictionary = [];
    await renderDictionary();

    type(addForm(), FROM, "firma");
    type(addForm(), TO, "Saludos,⏎Ana");
    await click(addForm(), "Agregar");

    expect(changes).toEqual([[{ from: "firma", to: "Saludos,\nAna" }]]);
    expect(texts()).toEqual(["firma → Saludos,⏎Ana"]);

    // Al editarla vuelve a verse como símbolo.
    await click(items()[0], "Editar");
    expect(field(items()[0], TO)).toHaveValue("Saludos,⏎Ana");
  });

  it("rf11_rejects_empty_and_repeated_phrases", async () => {
    await renderDictionary();

    type(addForm(), FROM, "   ");
    await click(addForm(), "Agregar");
    expect(field(addForm(), FROM)).toHaveAccessibleDescription(
      "Escribe la palabra o frase que dictas",
    );
    expect(field(addForm(), FROM)).toHaveFocus();
    expect(field(addForm(), TO)).toHaveAccessibleDescription(
      "Escribe el texto que la reemplaza",
    );

    type(addForm(), FROM, "PUNTO y Aparte");
    type(addForm(), TO, "x");
    await click(addForm(), "Agregar");
    expect(field(addForm(), FROM)).toHaveAccessibleDescription(
      "Esa frase ya está en el diccionario",
    );
    expect(field(addForm(), TO)).toBeValid();

    // Al editar, la frase no choca consigo misma, pero sí con las demás.
    await click(items()[1], "Editar");
    type(items()[1], FROM, "Punto y aparte");
    await click(items()[1], "Guardar");
    expect(field(items()[1], FROM)).toHaveAccessibleDescription(
      "Esa frase ya está en el diccionario",
    );
    expect(changes).toEqual([]);

    type(items()[1], FROM, "Dicta mi");
    await click(items()[1], "Guardar");
    expect(texts()).toEqual(["punto y aparte → ⏎", "Dicta mi → dicta-me"]);
  });

  it("rf11_forgets_the_repeated_phrase_error_when_it_is_deleted", async () => {
    await renderDictionary();
    type(addForm(), FROM, "dicta mi");
    type(addForm(), TO, "x");
    await click(addForm(), "Agregar");
    expect(field(addForm(), FROM)).toBeInvalid();

    await click(items()[1], "Borrar");

    expect(field(addForm(), FROM)).toBeValid();
    expect(field(addForm(), FROM)).toHaveValue("dicta mi");
  });

  it("rf11_shows_examples_when_empty", async () => {
    const examples = /^Todavía no hay reemplazos\. Por ejemplo: «punto y/;
    saved.dictionary = [{ from: "dicta mi", to: "dicta-me" }];
    await renderDictionary();
    expect(screen.queryByText(examples)).not.toBeInTheDocument();

    await click(items()[0], "Borrar");
    expect(screen.getByText(examples)).toBeInTheDocument();
  });

  it("rf11_keeps_the_draft_when_saving_fails", async () => {
    await renderDictionary();
    failure = "storage";
    const message = "No se pudieron guardar los ajustes";

    type(addForm(), FROM, "hiper x");
    type(addForm(), TO, "HyperX");
    await click(addForm(), "Agregar");
    expect(texts()).toHaveLength(2);
    expect(field(addForm(), FROM)).toHaveValue("hiper x");
    expect(within(addForm()).getByRole("alert")).toHaveTextContent(message);

    // El error se ve junto a la entrada que se quiso cambiar.
    await click(items()[1], "Borrar");
    expect(texts()).toHaveLength(2);
    expect(within(items()[1]).getByRole("alert")).toHaveTextContent(message);
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });

  it("rf11_shows_the_warning_when_the_last_replacement_is_gone", async () => {
    await renderDictionary();
    failure = "startFailed";

    await click(items()[1], "Borrar");

    expect(texts()).toEqual(["punto y aparte → ⏎"]);
    expect(within(addForm()).getByRole("alert")).toHaveTextContent(
      "El cambio se guardó, pero el dictado no pudo iniciar",
    );
  });
});
