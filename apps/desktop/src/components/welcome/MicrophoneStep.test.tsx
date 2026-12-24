import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import type { SettingsPayload } from "../../ipc/commands";
import { AUDIO_LEVEL, MICROPHONE_LEVEL } from "../../ipc/events";
import {
  initialMicTest,
  nextMicTest,
  SILENCE_MS,
  VOICE_COUNT,
  VOICE_LEVEL,
  type MicTestState,
} from "../../viewmodels/micTest";

const TITLE = "Prueba tu micrófono";
const SPEAK = "Di algo en voz alta";
const HEARD = "Te escuchamos bien";
const SILENT =
  "No se oye nada. Elige otro micrófono o revisa que no esté silenciado";
const FAILED =
  "No se pudo usar el micrófono. Revisa que Windows permita usarlo a las apps de escritorio";

/** Ajustes en el disco. */
let saved: SettingsPayload;
/** Llamadas a la prueba, en orden. */
let calls: [string, unknown][];
/** Micrófonos que no abren. `null` es el predeterminado. */
let broken: (string | null)[];
/** Si tiene valor, abrir el micrófono espera a esta promesa. */
let opening: Promise<void> | null;

beforeEach(() => {
  vi.useFakeTimers();
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [],
  };
  calls = [];
  broken = [];
  opening = null;
  mockIPC(
    async (cmd, payload) => {
      switch (cmd) {
        case "get_settings":
          return saved;
        case "get_models":
          return {
            models: [
              { name: "fast", size: 59_707_625, installed: false, partial: 0 },
            ],
            // Con una descarga en curso, la ventana empieza en este paso.
            download: {
              state: "downloading",
              model: "fast",
              downloaded: 25_000_000,
              total: 60_592_723,
            },
          };
        case "list_microphones":
          return ["Micrófono integrado", "Diadema"];
        case "set_microphone":
          saved = { ...saved, ...(payload as Partial<SettingsPayload>) };
          return saved;
        case "start_mic_test": {
          calls.push([cmd, payload]);
          await opening;
          const { microphone } = payload as { microphone: string | null };
          if (broken.includes(microphone)) {
            // Los comandos de Tauri rechazan con el valor serializado, no con un Error.
            // eslint-disable-next-line @typescript-eslint/only-throw-error
            throw null;
          }
          return null;
        }
        case "stop_mic_test":
          calls.push([cmd, payload]);
          return null;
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

/** Deja responder a los comandos pendientes, que esperan unos a otros. */
async function settle(action: () => void = () => undefined) {
  await act(async () => {
    action();
    await vi.advanceTimersByTimeAsync(0);
  });
}

async function renderStep() {
  const view = render(<App windowLabel="welcome" />);
  await settle();
  expect(screen.getByRole("heading", { name: TITLE })).toBeInTheDocument();
  return view;
}

async function hear(...levels: number[]) {
  for (const level of levels) {
    await settle(() => {
      void emit(MICROPHONE_LEVEL, { level });
    });
  }
}

async function elapse(ms: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

async function click(name: string) {
  await settle(() => {
    fireEvent.click(screen.getByRole("button", { name }));
  });
}

async function choose(microphone: string) {
  await settle(() => {
    fireEvent.change(screen.getByLabelText("Micrófono"), {
      target: { value: microphone },
    });
  });
}

function meter() {
  return screen.getByRole("meter", { name: "Volumen" });
}

/** Aplica varios niveles a la prueba. */
function levels(state: MicTestState, ...values: number[]): MicTestState {
  return values.reduce(
    (current, level) => nextMicTest(current, { type: "level", level }),
    state,
  );
}

const voice = (count: number) => Array<number>(count).fill(VOICE_LEVEL);
const listening = nextMicTest(initialMicTest, { type: "opened" });

describe("MicrophoneStep", () => {
  it("rf08_mic_test_confirms_voice_after_enough_levels", async () => {
    await renderStep();
    expect(calls).toEqual([["start_mic_test", { microphone: null }]]);
    expect(screen.getByRole("status")).toHaveTextContent(SPEAK);

    await hear(...voice(VOICE_COUNT - 1));
    expect(screen.getByRole("status")).toHaveTextContent(SPEAK);
    expect(meter()).toHaveAttribute("aria-valuenow", "35");
    await hear(0.8);
    expect(screen.getByRole("status")).toHaveTextContent(HEARD);
    expect(meter()).toHaveAttribute("aria-valuenow", "80");

    // Callar baja el medidor, pero el micrófono ya funcionó.
    await hear(0);
    await elapse(SILENCE_MS);
    expect(meter()).toHaveAttribute("aria-valuenow", "0");
    expect(screen.getByRole("status")).toHaveTextContent(HEARD);
  });

  it("rf08_mic_test_ignores_a_short_noise", () => {
    const noise = voice(VOICE_COUNT - 1);

    // Dos golpes no suman: los niveles con voz tienen que ser seguidos.
    const state = levels(listening, ...noise, 0, ...noise);
    expect(state.status).toBe("listening");
    expect(levels(state, VOICE_LEVEL).status).toBe("heard");

    // Un ruido continuo por debajo del límite tampoco es voz.
    const hum = Array<number>(100).fill(VOICE_LEVEL - 0.01);
    expect(levels(listening, ...hum).status).toBe("listening");
  });

  it("rf08_mic_test_suggests_another_microphone_after_five_seconds", async () => {
    await renderStep();

    await elapse(SILENCE_MS - 1);
    expect(screen.getByRole("status")).toHaveTextContent(SPEAK);
    await elapse(1);
    expect(screen.getByRole("status")).toHaveTextContent(SILENT);
    expect(screen.getByRole("button", { name: "Continuar" })).toBeEnabled();

    // Sigue escuchando: al quitar el silencio, lo confirma.
    await hear(...voice(VOICE_COUNT));
    expect(screen.getByRole("status")).toHaveTextContent(HEARD);
  });

  it("rf08_mic_test_restarts_with_the_chosen_microphone", async () => {
    await renderStep();
    await hear(...voice(VOICE_COUNT));
    expect(screen.getByRole("status")).toHaveTextContent(HEARD);

    await choose("Diadema");

    expect(calls).toEqual([
      ["start_mic_test", { microphone: null }],
      ["stop_mic_test", {}],
      ["start_mic_test", { microphone: "Diadema" }],
    ]);
    expect(saved.microphone).toBe("Diadema");
    expect(screen.getByRole("status")).toHaveTextContent(SPEAK);
    expect(meter()).toHaveAttribute("aria-valuenow", "0");

    // Los 5 segundos cuentan desde el micrófono nuevo.
    await elapse(SILENCE_MS);
    expect(screen.getByRole("status")).toHaveTextContent(SILENT);
  });

  it("rf08_mic_test_stops_when_leaving_the_step", async () => {
    await renderStep();
    await click("Continuar");
    expect(calls).toEqual([
      ["start_mic_test", { microphone: null }],
      ["stop_mic_test", {}],
    ]);
    expect(
      screen.queryByRole("heading", { name: TITLE }),
    ).not.toBeInTheDocument();
  });

  it("rf08_mic_test_never_closes_before_opening", async () => {
    let open = () => {};
    opening = new Promise((resolve) => {
      open = resolve;
    });
    await renderStep();

    // Cancelar la descarga también deja el paso, con el micrófono a medio abrir.
    await click("Cancelar");
    expect(calls).toEqual([["start_mic_test", { microphone: null }]]);

    await settle(open);
    expect(calls).toEqual([
      ["start_mic_test", { microphone: null }],
      ["stop_mic_test", {}],
    ]);
  });

  it("rf08_mic_test_explains_a_microphone_that_does_not_open", async () => {
    broken = [null];
    await renderStep();
    expect(screen.getByRole("alert")).toHaveTextContent(FAILED);

    // Sin micrófono abierto no se sugiere revisar el silencio.
    await elapse(SILENCE_MS);
    expect(screen.queryByText(SILENT)).not.toBeInTheDocument();

    await choose("Diadema");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(SPEAK);
  });

  it("rf08_mic_test_ignores_the_level_of_a_dictation", async () => {
    await renderStep();

    await settle(() => {
      void emit(AUDIO_LEVEL, { level: 1 });
    });

    expect(meter()).toHaveAttribute("aria-valuenow", "0");
  });

  it("rf08_continue_is_always_enabled", async () => {
    // El micrófono no responde: nunca termina de abrir.
    opening = new Promise(() => undefined);
    const stuck = await renderStep();
    expect(screen.getByRole("button", { name: "Continuar" })).toBeEnabled();
    stuck.unmount();

    opening = null;
    broken = [null];
    await renderStep();
    expect(screen.getByRole("alert")).toBeInTheDocument();

    // Tampoco espera a la descarga.
    expect(
      screen.getByLabelText("Descargando el modelo: 25 de 61 MB"),
    ).toBeInTheDocument();
    await click("Continuar");
    expect(screen.getByRole("button", { name: "Terminar" })).toBeEnabled();
  });
});
