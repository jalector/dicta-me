import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "../../App";
import type { SettingsPayload } from "../../ipc/commands";
import {
  APP_NOTICE,
  MODEL_DOWNLOAD,
  type DownloadPayload,
  type NoticeName,
} from "../../ipc/events";

const TITLE = "Haz tu primer dictado";
const WAITING = "Podrás dictar en cuanto termine la descarga";
const HOLD =
  "Mantén Ctrl+Alt+Espacio, di «Hola, este es mi primer dictado» y suelta";
const TOGGLE =
  "Pulsa F9, di «Hola, este es mi primer dictado» y pulsa otra vez";
const DONE =
  "¡Listo! Funciona igual en cualquier app: pon el cursor donde quieras escribir y usa el atajo";
const TAKEN = "Otra app usa este atajo. Elige otro para poder dictar";

const DOWNLOADING: DownloadPayload = {
  state: "downloading",
  model: "fast",
  downloaded: 25_000_000,
  total: 60_592_723,
};

/** Ajustes en el disco. */
let saved: SettingsPayload;
/** El modelo de los ajustes está en el disco. */
let installed: boolean;
/** Lo que responde `get_models` sobre la descarga. */
let download: DownloadPayload;
/** Lo que responde `startup_notice`: `null` si hay dictado o falta el modelo. */
let notice: NoticeName | null;
/** Error con el que falla el siguiente `set_hotkey`. */
let failure: string | null;
let closed: number;

beforeEach(() => {
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [],
  };
  installed = false;
  download = DOWNLOADING;
  notice = null;
  failure = null;
  closed = 0;
  mockIPC(
    (cmd, payload) => {
      switch (cmd) {
        case "get_settings":
          return saved;
        case "get_models":
          return {
            models: [
              { name: "fast", size: 59_707_625, installed, partial: 0 },
              {
                name: "accurate",
                size: 190_085_487,
                installed: false,
                partial: 0,
              },
            ],
            download,
          };
        case "startup_notice":
          return notice;
        case "list_microphones":
          return [];
        case "set_hotkey":
          if (failure !== null) {
            // Los comandos de Tauri rechazan con el valor serializado, no con un Error.
            // eslint-disable-next-line @typescript-eslint/only-throw-error
            throw failure;
          }
          saved = { ...saved, ...(payload as Partial<SettingsPayload>) };
          return saved;
        case "close_welcome":
          closed += 1;
          return null;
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

async function click(name: string) {
  await settle(() => {
    fireEvent.click(screen.getByRole("button", { name }));
  });
}

/** Abre la ventana con la descarga en curso y llega al paso 3. */
async function renderStep() {
  render(<App windowLabel="welcome" />);
  await act(async () => {});
  await click("Continuar");
  expect(screen.getByRole("heading", { name: TITLE })).toBeInTheDocument();
}

/** La descarga terminó y Rust aplicó el modelo. */
async function finishDownload() {
  installed = true;
  download = { state: "idle" };
  await settle(() => {
    if (notice !== null) {
      void emit(APP_NOTICE, { notice });
    }
    void emit(MODEL_DOWNLOAD, download);
  });
}

function box() {
  return screen.getByRole("textbox", { name: TITLE });
}

function status() {
  return screen.getByRole("status");
}

/** Captura una tecla sola, como F9, y deja aplicar el cambio. */
async function captureKey(code: string) {
  screen.getByRole("button", { name: "Cambiar" }).focus();
  await click("Cambiar");
  const capturing = screen.getByText("Pulsa el nuevo atajo. Esc para cancelar");
  expect(capturing).toBeInTheDocument();
  // «Cancelar» también está en la barra de la descarga: el del atajo tiene el foco.
  const button = document.activeElement as HTMLElement;
  fireEvent.keyDown(button, { code });
  await settle(() => {
    fireEvent.keyUp(button, { code });
  });
}

describe("DictationStep", () => {
  it("rf08_dictation_step_waits_for_the_model", async () => {
    await renderStep();
    expect(status()).toHaveTextContent(WAITING);
    expect(box()).toHaveFocus();

    // Los archivos ya están, pero la sesión todavía no usa el modelo.
    installed = true;
    await settle(() => {
      void emit(MODEL_DOWNLOAD, { state: "applying", model: "fast" });
    });
    expect(status()).toHaveTextContent(WAITING);

    await finishDownload();
    expect(status()).toHaveTextContent(HOLD);
    expect(box()).toHaveAccessibleDescription(HOLD);
    expect(box()).toHaveFocus();
  });

  it("rf08_dictation_step_still_waits_after_a_download_without_model", async () => {
    await renderStep();

    // Falló, y la barra ofrece Reintentar.
    await settle(() => {
      void emit(MODEL_DOWNLOAD, {
        state: "failed",
        model: "fast",
        error: "network",
      });
    });
    expect(status()).toHaveTextContent(WAITING);

    // Se canceló desde la ventana de ajustes.
    download = { state: "idle" };
    await settle(() => {
      void emit(MODEL_DOWNLOAD, download);
    });
    expect(status()).toHaveTextContent(WAITING);
  });

  it("rf08_dictation_step_shows_the_hotkey_for_each_mode", async () => {
    await renderStep();
    await finishDownload();
    expect(status()).toHaveTextContent(HOLD);

    // El modo no se cambia aquí: viene de los ajustes.
    saved = { ...saved, mode: "toggle" };
    await captureKey("F9");
    expect(status()).toHaveTextContent(TOGGLE);
  });

  it("rf08_dictation_step_confirms_the_first_text", async () => {
    await renderStep();
    await finishDownload();

    // Escribir a mano no es dictar.
    fireEvent.change(box(), { target: { value: "Hola" } });
    expect(status()).toHaveTextContent(HOLD);

    fireEvent.paste(box());
    fireEvent.change(box(), {
      target: { value: "Hola, este es mi primer dictado." },
    });

    expect(status()).toHaveTextContent(DONE);
    expect(box()).toHaveValue("Hola, este es mi primer dictado.");
  });

  it("rf08_dictation_step_offers_another_hotkey_when_taken", async () => {
    await renderStep();
    notice = "hotkeyUnavailable";
    await finishDownload();

    expect(screen.getByRole("alert")).toHaveTextContent(TAKEN);
    // No pide usar un atajo que no funciona.
    expect(status()).toBeEmptyDOMElement();

    // El elegido también está ocupado: el foco se queda para probar otro.
    failure = "hotkeyTaken";
    await captureKey("F8");
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Otra app ya usa ese atajo. Elige otro",
    );
    expect(screen.getByRole("button", { name: "Cambiar" })).toHaveFocus();

    failure = null;
    notice = null;
    await captureKey("F9");

    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(status()).toHaveTextContent(
      "Mantén F9, di «Hola, este es mi primer dictado» y suelta",
    );
    expect(box()).toHaveFocus();
  });

  it("rf08_dictation_step_explains_when_dictation_does_not_start", async () => {
    await renderStep();
    notice = "startFailed";
    await finishDownload();

    expect(screen.getByRole("alert")).toHaveTextContent(
      "Sin dictado: no se pudo iniciar",
    );
    expect(status()).toBeEmptyDOMElement();
  });

  it("rf08_finish_closes_the_window", async () => {
    // No espera a la descarga ni al dictado.
    await renderStep();
    await click("Terminar");

    expect(closed).toBe(1);
  });
});
