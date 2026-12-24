import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ModelInfo, SettingsPayload } from "../../ipc/commands";
import {
  MODEL_DOWNLOAD,
  SETTINGS_CHANGED,
  type DownloadErrorName,
  type DownloadPayload,
  type ModelName,
} from "../../ipc/events";
import { WAITING_MS } from "../../viewmodels/useSettings";
import { SettingsWindow } from "./SettingsWindow";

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
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [],
  };
  fast = { name: "fast", size: 59_707_625, installed: true, partial: 0 };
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

afterEach(() => {
  vi.useRealTimers();
});

/** Deja responder a los comandos pendientes. */
async function settle(action: () => void) {
  await act(async () => {
    action();
    await Promise.resolve();
  });
  await act(async () => {});
}

async function renderModels() {
  render(<SettingsWindow />);
  await settle(() => {
    fireEvent.click(screen.getByRole("tab", { name: "Modelo" }));
  });
}

/** El hilo de la descarga cambió de estado. */
async function report(state: DownloadPayload) {
  download = state;
  await settle(() => {
    void emit(MODEL_DOWNLOAD, state);
  });
}

function downloading(downloaded: number, model: ModelName = "accurate") {
  return report({
    state: "downloading",
    model,
    downloaded,
    total: 190_970_585,
  });
}

function item(label: string): HTMLElement {
  const found = screen
    .getAllByRole("listitem")
    .find((row) => within(row).queryByRole("heading", { name: label }));
  if (found === undefined) {
    throw new Error(`no está el modelo ${label}`);
  }
  return found;
}

function itemButton(label: string): HTMLElement {
  return within(item(label)).getByRole("button");
}

async function click(button: HTMLElement) {
  await settle(() => {
    fireEvent.click(button);
  });
}

describe("ModelTab", () => {
  it("rf07_shows_both_models_with_size_and_state", async () => {
    await renderModels();

    expect(item("Rápido")).toHaveTextContent("60 MB · En uso");
    expect(item("Rápido")).toHaveTextContent(
      "Responde antes. Recomendado para la mayoría de las computadoras",
    );
    expect(within(item("Rápido")).queryByRole("button")).toBeNull();

    expect(item("Preciso")).toHaveTextContent("190 MB");
    expect(item("Preciso")).toHaveTextContent(
      "Se equivoca menos, pero tarda más en escribir",
    );
    expect(item("Preciso")).not.toHaveTextContent("Descargado");
    expect(itemButton("Preciso")).toHaveTextContent("Descargar y usar");
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("rf07_a_missing_model_is_not_in_use", async () => {
    // Los ajustes piden el rápido, pero su archivo no está.
    fast.installed = false;
    await renderModels();

    expect(item("Rápido")).not.toHaveTextContent("En uso");
    expect(itemButton("Rápido")).toHaveTextContent("Descargar y usar");
  });

  it("rf07_changes_to_an_installed_model", async () => {
    accurate.installed = true;
    await renderModels();
    expect(item("Preciso")).toHaveTextContent("190 MB · Descargado");
    expect(itemButton("Preciso")).toHaveTextContent("Usar");

    await click(itemButton("Preciso"));

    // No usa la red.
    expect(calls).toEqual([["set_model", { model: "accurate" }]]);
    expect(item("Preciso")).toHaveTextContent("En uso");
    expect(item("Rápido")).toHaveTextContent("Descargado");
    expect(itemButton("Rápido")).toHaveTextContent("Usar");
  });

  it("rf07_a_damaged_model_goes_back_to_download", async () => {
    accurate.installed = true;
    await renderModels();
    failure = "modelMissing";
    // El comando borra el archivo dañado.
    accurate = { ...accurate, installed: false };

    await click(itemButton("Preciso"));

    expect(screen.getByRole("alert")).toHaveTextContent(
      "Ese modelo falta o está dañado. Descárgalo otra vez",
    );
    expect(item("Rápido")).toHaveTextContent("En uso");
    expect(itemButton("Preciso")).toHaveTextContent("Descargar y usar");
  });

  it("rf08_downloads_and_uses_a_missing_model", async () => {
    await renderModels();

    await click(itemButton("Preciso"));
    expect(calls).toEqual([["start_download", { model: "accurate" }]]);

    await downloading(100_000_000);
    // Mientras tanto se sigue dictando con el actual.
    expect(item("Rápido")).toHaveTextContent("En uso");

    await report({ state: "applying", model: "accurate" });
    expect(screen.getByLabelText("Preparando el modelo…")).toBeInTheDocument();

    // La app guardó el modelo nuevo al terminar.
    accurate = { ...accurate, installed: true };
    saved = { ...saved, model: "accurate" };
    await settle(() => {
      void emit(SETTINGS_CHANGED);
    });
    await report({ state: "idle" });

    expect(item("Preciso")).toHaveTextContent("En uso");
    expect(item("Rápido")).toHaveTextContent("Descargado");
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("rf08_shows_progress_and_cancels", async () => {
    // La descarga ya había empezado al abrir la ventana.
    download = {
      state: "downloading",
      model: "accurate",
      downloaded: 25_000_000,
      total: 190_970_585,
    };
    await renderModels();
    const bar = screen.getByLabelText("Descargando el modelo: 25 de 191 MB");
    expect(bar).toHaveAttribute("max", "190970585");
    expect(bar).toHaveAttribute("value", "25000000");

    await downloading(50_400_000);
    expect(
      screen.getByLabelText("Descargando el modelo: 50 de 191 MB"),
    ).toHaveAttribute("value", "50400000");

    await click(screen.getByRole("button", { name: "Cancelar" }));
    expect(calls).toEqual([["cancel_download", {}]]);
    expect(screen.getByLabelText("Cancelando…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancelar" })).toBeDisabled();

    // Puede llegar un avance más antes de que el hilo se entere.
    await downloading(51_000_000);
    expect(screen.getByLabelText("Cancelando…")).toBeInTheDocument();

    accurate = { ...accurate, partial: 51_000_000 };
    await report({ state: "idle" });
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    expect(itemButton("Preciso")).toHaveTextContent("Continuar descarga");
  });

  it("rf08_shows_every_download_error_with_retry", async () => {
    await renderModels();
    const rows: [DownloadErrorName, string][] = [
      ["network", "Se cortó la descarga. Revisa tu conexión a internet"],
      [
        "storage",
        "No se pudo guardar el modelo. Revisa que haya espacio en el disco",
      ],
      ["checksum", "El archivo llegó dañado. Hay que descargarlo otra vez"],
    ];

    for (const [error, message] of rows) {
      calls = [];
      await report({ state: "failed", model: "accurate", error });
      expect(screen.getByRole("alert")).toHaveTextContent(message);

      await click(screen.getByRole("button", { name: "Reintentar" }));
      expect(calls).toEqual([["start_download", { model: "accurate" }]]);

      await downloading(0);
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    }
  });

  it("rf08_offers_to_continue_a_partial_download", async () => {
    accurate.partial = 80_000_000;
    await renderModels();
    expect(itemButton("Preciso")).toHaveTextContent("Continuar descarga");

    await click(itemButton("Preciso"));

    expect(calls).toEqual([["start_download", { model: "accurate" }]]);
  });

  it("rf08_disables_model_buttons_while_downloading", async () => {
    fast.installed = false;
    await renderModels();
    expect(itemButton("Rápido")).toBeEnabled();
    expect(itemButton("Preciso")).toBeEnabled();

    await downloading(0);
    expect(itemButton("Rápido")).toBeDisabled();
    expect(itemButton("Preciso")).toBeDisabled();

    await report({ state: "applying", model: "accurate" });
    expect(itemButton("Rápido")).toBeDisabled();
    expect(itemButton("Preciso")).toBeDisabled();

    // Después de un error se puede elegir otro modelo.
    await report({ state: "failed", model: "accurate", error: "network" });
    expect(itemButton("Rápido")).toBeEnabled();
    expect(itemButton("Preciso")).toBeEnabled();
  });

  it("rf08_explains_the_wait_for_a_dictation", async () => {
    await renderModels();

    await report({ state: "applying", model: "accurate" });
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(WAITING_MS);
    });
    expect(screen.getByRole("status")).toHaveTextContent(
      "Se aplicará al terminar el dictado en curso",
    );

    await report({ state: "idle" });
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});
