import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import type { SettingsPayload } from "../../ipc/commands";
import { SettingsWindow } from "./SettingsWindow";

const DEFAULT = "Predeterminado del sistema";
const FALLBACK = "Mientras tanto se usa el predeterminado del sistema";

/** Ajustes en el disco. */
let saved: SettingsPayload;
/** Micrófonos conectados, o `null` si no se pueden leer. */
let connected: string[] | null;
let changes: unknown[];
/** Error con el que falla el siguiente cambio. */
let failure: string | null;

beforeEach(() => {
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [],
  };
  connected = ["Micrófono integrado", "Diadema"];
  changes = [];
  failure = null;
  mockIPC(
    (cmd, payload) => {
      switch (cmd) {
        case "get_settings":
          return saved;
        case "list_microphones":
          if (connected === null) {
            throw new Error("audio");
          }
          return connected;
        case "set_microphone":
          changes.push(payload);
          if (failure !== null) {
            // Los comandos de Tauri rechazan con el valor serializado, no con un Error.
            // eslint-disable-next-line @typescript-eslint/only-throw-error
            throw failure;
          }
          saved = { ...saved, ...(payload as Partial<SettingsPayload>) };
          return saved;
      }
    },
    { shouldMockEvents: true },
  );
});

async function renderAudio() {
  render(<SettingsWindow />);
  await act(async () => {
    fireEvent.click(screen.getByRole("tab", { name: "Audio" }));
    await Promise.resolve();
  });
  await act(async () => {});
}

function select(): HTMLSelectElement {
  return screen.getByLabelText("Micrófono");
}

function options() {
  return Array.from(select().options, (option) => option.text);
}

async function choose(value: string) {
  await act(async () => {
    fireEvent.change(select(), { target: { value } });
    await Promise.resolve();
  });
  await act(async () => {});
}

async function focusWindow() {
  await act(async () => {
    fireEvent.focus(window);
    await Promise.resolve();
  });
}

describe("AudioTab", () => {
  it("rf07_changes_microphone", async () => {
    await renderAudio();
    expect(options()).toEqual([DEFAULT, "Micrófono integrado", "Diadema"]);
    expect(select()).toHaveDisplayValue(DEFAULT);

    await choose("Diadema");
    expect(select()).toHaveDisplayValue("Diadema");

    // El predeterminado se guarda como `null`, no como un nombre.
    await choose("");
    expect(select()).toHaveDisplayValue(DEFAULT);
    expect(changes).toEqual([{ microphone: "Diadema" }, { microphone: null }]);
  });

  it("rf07_keeps_missing_microphone_as_not_connected", async () => {
    saved.microphone = "Micrófono USB";
    await renderAudio();

    expect(select()).toHaveDisplayValue("Micrófono USB (no conectado)");
    expect(screen.getByText(FALLBACK)).toBeInTheDocument();
    // Mostrarlo no cambia los ajustes: al reconectarlo se vuelve a usar.
    expect(changes).toEqual([]);

    await choose("Diadema");
    expect(options()).toEqual([DEFAULT, "Micrófono integrado", "Diadema"]);
    expect(screen.queryByText(FALLBACK)).not.toBeInTheDocument();
  });

  it("rf07_reloads_microphones_on_window_focus", async () => {
    saved.microphone = "Micrófono USB";
    await renderAudio();
    expect(select()).toHaveDisplayValue("Micrófono USB (no conectado)");

    connected = ["Micrófono integrado", "Micrófono USB"];
    await focusWindow();

    expect(options()).toEqual([
      DEFAULT,
      "Micrófono integrado",
      "Micrófono USB",
    ]);
    expect(select()).toHaveDisplayValue("Micrófono USB");
    expect(screen.queryByText(FALLBACK)).not.toBeInTheDocument();
  });

  it("rf07_explains_when_microphones_cannot_be_read", async () => {
    saved.microphone = "Diadema";
    connected = null;
    await renderAudio();

    expect(screen.getByRole("alert")).toHaveTextContent(
      "No se pudo leer la lista de micrófonos",
    );
    // No se sabe si está conectado, así que no dice que falta.
    expect(select()).toHaveDisplayValue("Diadema");

    connected = ["Diadema"];
    await focusWindow();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("rf07_shows_error_and_keeps_previous_microphone", async () => {
    await renderAudio();
    failure = "storage";

    await choose("Diadema");

    expect(screen.getByRole("alert")).toHaveTextContent(
      "No se pudieron guardar los ajustes",
    );
    expect(select()).toHaveDisplayValue(DEFAULT);
  });
});
