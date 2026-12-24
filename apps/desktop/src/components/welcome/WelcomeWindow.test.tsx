import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "../../App";
import type { ModelInfo, SettingsPayload } from "../../ipc/commands";
import { MODEL_DOWNLOAD, type DownloadPayload } from "../../ipc/events";

const TITLE = "Te damos la bienvenida a dicta-me";

/** Ajustes en el disco. */
let saved: SettingsPayload;
/** Modelos en el disco. */
let fast: ModelInfo;
let accurate: ModelInfo;
/** Lo que responde `get_models` sobre la descarga. */
let download: DownloadPayload;
/** Llamadas que cambian algo, en orden. */
let calls: [string, unknown][];
/** Error con el que falla el siguiente `set_model`. */
let failure: string | null;

beforeEach(() => {
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [],
  };
  fast = { name: "fast", size: 59_707_625, installed: false, partial: 0 };
  accurate = {
    name: "accurate",
    size: 190_085_487,
    installed: false,
    partial: 0,
  };
  download = { state: "idle" };
  calls = [];
  failure = null;
  mockIPC(
    (cmd, payload) => {
      switch (cmd) {
        case "get_settings":
          return saved;
        case "get_models":
          return { models: [fast, accurate], download };
        case "start_download":
        case "cancel_download":
        case "close_welcome":
          calls.push([cmd, payload]);
          return null;
        case "set_model":
          calls.push([cmd, payload]);
          if (failure !== null) {
            // Los comandos de Tauri rechazan con el valor serializado, no con un Error.
            // eslint-disable-next-line @typescript-eslint/only-throw-error
            throw failure;
          }
          saved = { ...saved, ...(payload as Partial<SettingsPayload>) };
          return saved;
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
});

/** Deja responder a los comandos pendientes. */
async function settle(action: () => void) {
  await act(async () => {
    action();
    await Promise.resolve();
  });
  await act(async () => {});
}

async function renderWelcome() {
  const view = render(<App windowLabel="welcome" />);
  await act(async () => {});
  return view;
}

/** El hilo de la descarga cambió de estado. */
async function report(state: DownloadPayload) {
  download = state;
  await settle(() => {
    void emit(MODEL_DOWNLOAD, state);
  });
}

async function click(name: string) {
  await settle(() => {
    fireEvent.click(screen.getByRole("button", { name }));
  });
}

function option(name: string) {
  return screen.getByRole("radio", { name });
}

describe("WelcomeWindow", () => {
  it("rf08_welcome_window_renders_the_first_step", async () => {
    await renderWelcome();

    expect(screen.getByRole("heading", { name: TITLE })).toHaveFocus();
    expect(option("Rápido")).toBeChecked();
    expect(option("Rápido")).toHaveAccessibleDescription(
      "Responde antes. Recomendado para la mayoría de las computadoras 60 MB",
    );
    expect(option("Preciso")).toHaveAccessibleDescription(
      "Se equivoca menos, pero tarda más en escribir 190 MB",
    );
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    // No es la ventana de ajustes ni la píldora.
    expect(screen.queryByRole("tablist")).not.toBeInTheDocument();

    fireEvent.click(option("Preciso"));
    await click("Descargar");

    expect(calls).toEqual([["start_download", { model: "accurate" }]]);
    expect(
      screen.queryByRole("heading", { name: TITLE }),
    ).not.toBeInTheDocument();
  });

  it("rf08_preselects_the_partial_model_or_the_saved_one", async () => {
    saved.model = "accurate";
    let window = await renderWelcome();
    expect(option("Preciso")).toBeChecked();
    expect(
      screen.getByRole("button", { name: "Descargar" }),
    ).toBeInTheDocument();
    window.unmount();

    // La descarga del rápido quedó a medias.
    fast.partial = 20_000_000;
    window = await renderWelcome();
    expect(option("Rápido")).toBeChecked();
    expect(
      screen.getByRole("button", { name: "Continuar descarga" }),
    ).toBeInTheDocument();
    window.unmount();

    // Con las dos a medias, decide el modelo de los ajustes.
    accurate.partial = 20_000_000;
    await renderWelcome();
    expect(option("Preciso")).toBeChecked();
  });

  it("rf08_uses_an_already_installed_model", async () => {
    // Falta el modelo de los ajustes, pero el otro está completo.
    saved.model = "accurate";
    fast.installed = true;
    await renderWelcome();

    fireEvent.click(option("Rápido"));
    expect(option("Rápido")).toHaveAccessibleDescription(/60 MB · Descargado$/);
    failure = "modelMissing";
    await click("Usar este modelo");

    // Estaba dañado: hay que elegir otra vez.
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Ese modelo falta o está dañado. Descárgalo otra vez",
    );
    expect(screen.getByRole("heading", { name: TITLE })).toBeInTheDocument();

    failure = null;
    await click("Usar este modelo");

    // No usa la red.
    expect(calls).toEqual([
      ["set_model", { model: "fast" }],
      ["set_model", { model: "fast" }],
    ]);
    expect(
      screen.queryByRole("heading", { name: TITLE }),
    ).not.toBeInTheDocument();
  });

  it("rf08_cancel_returns_to_the_model_step", async () => {
    // La ventana se abre con la descarga en curso: el modelo ya está elegido.
    download = {
      state: "downloading",
      model: "fast",
      downloaded: 25_000_000,
      total: 60_592_723,
    };
    await renderWelcome();
    expect(
      screen.queryByRole("heading", { name: TITLE }),
    ).not.toBeInTheDocument();
    expect(
      screen.getByLabelText("Descargando el modelo: 25 de 61 MB"),
    ).toBeInTheDocument();

    await click("Cancelar");

    expect(calls).toEqual([["cancel_download", {}]]);
    expect(screen.getByRole("heading", { name: TITLE })).toHaveFocus();
    // Todavía no se puede empezar otra: el hilo sigue cerrando la anterior.
    expect(screen.getByLabelText("Cancelando…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Descargar" })).toBeDisabled();

    fast = { ...fast, partial: 25_000_000 };
    await report({ state: "idle" });
    expect(option("Rápido")).toBeChecked();
    expect(
      screen.getByRole("button", { name: "Continuar descarga" }),
    ).toBeEnabled();

    fireEvent.click(option("Preciso"));
    await click("Descargar");
    expect(calls).toEqual([
      ["cancel_download", {}],
      ["start_download", { model: "accurate" }],
    ]);
  });

  it("rf08_stays_after_the_model_step_when_the_download_ends", async () => {
    await renderWelcome();
    await click("Descargar");
    await report({
      state: "downloading",
      model: "fast",
      downloaded: 0,
      total: 60_592_723,
    });

    fast = { ...fast, installed: true };
    await report({ state: "idle" });

    expect(
      screen.queryByRole("heading", { name: TITLE }),
    ).not.toBeInTheDocument();
    await click("Continuar");
    await click("Terminar");
    expect(calls).toEqual([
      ["start_download", { model: "fast" }],
      ["close_welcome", {}],
    ]);
  });
});
