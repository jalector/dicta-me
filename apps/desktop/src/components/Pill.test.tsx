import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  APP_NOTICE,
  AUDIO_LEVEL,
  STATE_CHANGED,
  type NoticeName,
  type SessionErrorName,
  type StatePayload,
} from "../ipc/events";
import { DONE_MS, MESSAGE_MS } from "../viewmodels/pillState";
import { usePill } from "../viewmodels/usePill";
import { Pill } from "./Pill";

const RECORDING: StatePayload = { state: "recording", error: null };
const TRANSCRIBING: StatePayload = { state: "transcribing", error: null };
const INSERTING: StatePayload = { state: "inserting", error: null };
const IDLE: StatePayload = { state: "idle", error: null };

function failed(error: SessionErrorName): StatePayload {
  return { state: "error", error };
}

/** Valor de cada llamada a `set_pill_visible`, en orden. */
let visibility: boolean[];
/** Lo que responde `startup_notice`: `null` si el arranque salió bien. */
let startupNotice: NoticeName | null;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  visibility = [];
  startupNotice = null;
  mockIPC(
    (cmd, payload) => {
      if (cmd === "set_pill_visible") {
        visibility.push((payload as { visible: boolean }).visible);
      }
      if (cmd === "startup_notice") {
        return startupNotice;
      }
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  vi.useRealTimers();
});

async function session(...payloads: StatePayload[]) {
  for (const payload of payloads) {
    await act(() => emit(STATE_CHANGED, payload));
  }
}

async function level(value: number) {
  await act(() => emit(AUDIO_LEVEL, { level: value }));
}

async function notice(name: NoticeName) {
  await act(() => emit(APP_NOTICE, { notice: name }));
}

const NOTICE_TEXTS: [NoticeName, string][] = [
  ["hotkeyUnavailable", "Sin dictado: el atajo no está disponible"],
  ["startFailed", "Sin dictado: no se pudo iniciar"],
  ["downloadFailed", "No se pudo descargar el modelo. Reintenta en Ajustes"],
];

function elapse(ms: number) {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

/** Escala vertical de cada barra de la onda. */
function barScales(container: HTMLElement): string[] {
  return Array.from(
    container.querySelectorAll<HTMLElement>(".pill-wave-bar"),
    (bar) => bar.style.transform,
  );
}

describe("Pill", () => {
  it("rf05_shows_listening_with_wave_while_recording", async () => {
    const { container } = render(<Pill />);
    expect(container).toBeEmptyDOMElement();

    await session(RECORDING);

    expect(screen.getByRole("status")).toHaveTextContent("Escuchando");
    // La onda empieza plana.
    const flat = barScales(container);
    expect(flat).toHaveLength(24);
    expect(new Set(flat).size).toBe(1);

    await level(0.8);

    // El nivel nuevo entra por la derecha.
    const scales = barScales(container);
    expect(scales[23]).not.toBe(flat[23]);
    expect(scales.slice(0, 23)).toEqual(flat.slice(0, 23));
  });

  it("rf05_keeps_last_24_levels", async () => {
    const { result } = renderHook(() => usePill());
    await session(RECORDING);

    for (let i = 0; i < 30; i++) {
      await level(i / 100);
    }

    expect(result.current).toEqual({
      kind: "listening",
      levels: Array.from({ length: 24 }, (_, i) => (i + 6) / 100),
    });
  });

  it("rf05_ignores_levels_when_not_listening", async () => {
    const { result } = renderHook(() => usePill());

    await level(0.5);
    expect(result.current).toEqual({ kind: "hidden" });

    await session(RECORDING, TRANSCRIBING);
    await level(0.5);
    expect(result.current).toEqual({ kind: "transcribing" });

    // Un dictado nuevo empieza con la onda vacía.
    await session(INSERTING, IDLE, RECORDING);
    expect(result.current).toEqual({ kind: "listening", levels: [] });
  });

  it("rf05_shows_transcribing_until_text_is_pasted", async () => {
    render(<Pill />);

    await session(RECORDING, TRANSCRIBING);
    expect(screen.getByRole("status")).toHaveTextContent("Transcribiendo");

    // «Transcribiendo» no vence: dura lo que tarde el modelo.
    elapse(MESSAGE_MS * 3);
    await session(INSERTING);
    expect(screen.getByRole("status")).toHaveTextContent("Transcribiendo");

    await session(IDLE);
    expect(screen.getByRole("status")).toHaveTextContent("Listo");
  });

  it("rf05_shows_done_for_one_second_after_paste", async () => {
    const { container } = render(<Pill />);
    await session(RECORDING, TRANSCRIBING, INSERTING, IDLE);

    elapse(DONE_MS - 1);
    expect(screen.getByRole("status")).toHaveTextContent("Listo");

    elapse(1);
    expect(container).toBeEmptyDOMElement();
  });

  it("rf05_shows_every_session_error_for_four_seconds", async () => {
    const { container } = render(<Pill />);
    const errors: [SessionErrorName, string][] = [
      ["microphone", "No se pudo usar el micrófono"],
      ["noSpeech", "No se reconoció ninguna voz"],
      ["transcription", "No se pudo transcribir el audio"],
      ["paste", "No se pudo pegar. El texto está en el historial"],
    ];

    for (const [error, message] of errors) {
      await session(RECORDING, failed(error), IDLE);

      const status = screen.getByRole("status");
      expect(status).toHaveTextContent(message);
      expect(container.querySelector(".pill")).toHaveClass("pill-error");

      elapse(MESSAGE_MS - 1);
      expect(screen.getByRole("status")).toHaveTextContent(message);
      elapse(1);
      expect(container).toBeEmptyDOMElement();
    }
  });

  it("rf05_idle_after_error_keeps_the_message", async () => {
    const { container } = render(<Pill />);
    await session(RECORDING, TRANSCRIBING, failed("noSpeech"));

    elapse(1000);
    await session(IDLE);
    expect(screen.getByRole("status")).toHaveTextContent(
      "No se reconoció ninguna voz",
    );

    // `idle` no reinicia el temporizador: vence 4 s después del error.
    elapse(MESSAGE_MS - 1000);
    expect(container).toBeEmptyDOMElement();
  });

  it("rf05_new_dictation_replaces_message_and_cancels_its_timer", async () => {
    render(<Pill />);
    await session(RECORDING, TRANSCRIBING, failed("noSpeech"), IDLE);
    elapse(MESSAGE_MS - 100);

    await session(RECORDING);
    expect(screen.getByRole("status")).toHaveTextContent("Escuchando");

    // El temporizador del error ya no oculta la píldora.
    elapse(MESSAGE_MS);
    expect(screen.getByRole("status")).toHaveTextContent("Escuchando");
  });

  it("rf05_shows_window_only_while_there_is_something_to_show", async () => {
    render(<Pill />);
    await session({ state: "paused", error: null }, IDLE);
    expect(visibility).toEqual([]);

    await session(RECORDING);
    await level(0.3);
    await session(TRANSCRIBING, INSERTING, IDLE);
    expect(visibility).toEqual([true]);
    elapse(DONE_MS);
    expect(visibility).toEqual([true, false]);

    await session(RECORDING, failed("microphone"), IDLE);
    expect(visibility).toEqual([true, false, true]);
    elapse(MESSAGE_MS);
    expect(visibility).toEqual([true, false, true, false]);
  });

  it("rf05_shows_startup_notice_on_load", async () => {
    startupNotice = "startFailed";

    const { container } = render(<Pill />);
    // Deja responder a `startup_notice`.
    await act(async () => {});

    expect(screen.getByRole("status")).toHaveTextContent(
      "Sin dictado: no se pudo iniciar",
    );
    expect(container.querySelector(".pill")).toHaveClass("pill-error");
    expect(visibility).toEqual([true]);

    elapse(MESSAGE_MS);
    expect(container).toBeEmptyDOMElement();
    expect(visibility).toEqual([true, false]);
  });

  it("rf05_shows_notice_event_for_four_seconds", async () => {
    const { container } = render(<Pill />);

    for (const [name, text] of NOTICE_TEXTS) {
      await notice(name);

      expect(screen.getByRole("status")).toHaveTextContent(text);
      expect(container.querySelector(".pill")).toHaveClass("pill-error");

      elapse(MESSAGE_MS - 1);
      expect(screen.getByRole("status")).toHaveTextContent(text);
      elapse(1);
      expect(container).toBeEmptyDOMElement();
    }
  });

  it("rf05_ignores_notices_while_dictating", async () => {
    render(<Pill />);

    await session(RECORDING);
    await notice("startFailed");
    expect(screen.getByRole("status")).toHaveTextContent("Escuchando");

    await session(TRANSCRIBING);
    await notice("startFailed");
    expect(screen.getByRole("status")).toHaveTextContent("Transcribiendo");

    // Después de pegar, el aviso sí reemplaza a «Listo».
    await session(INSERTING, IDLE);
    await notice("startFailed");
    expect(screen.getByRole("status")).toHaveTextContent(
      "Sin dictado: no se pudo iniciar",
    );
  });

  it("rnf06_unsupported_cpu_notice_is_an_error", async () => {
    startupNotice = "cpuUnsupported";

    const { container } = render(<Pill />);
    // Deja responder a `startup_notice`.
    await act(async () => {});

    expect(screen.getByRole("status")).toHaveTextContent(
      "Sin dictado: este procesador no es compatible",
    );
    expect(container.querySelector(".pill")).toHaveClass("pill-error");
  });

  it("rf08_model_ready_notice_is_not_an_error", async () => {
    const { container } = render(<Pill />);

    await notice("modelReady");

    expect(screen.getByRole("status")).toHaveTextContent(
      "El modelo está listo. Ya puedes dictar",
    );
    const pill = container.querySelector(".pill");
    expect(pill).toHaveClass("pill-info");
    expect(pill).not.toHaveClass("pill-error");

    elapse(MESSAGE_MS);
    expect(container).toBeEmptyDOMElement();
  });

  it("rf05_already_running_notice_is_not_an_error", async () => {
    const { container } = render(<Pill />);

    await notice("alreadyRunning");

    expect(screen.getByRole("status")).toHaveTextContent(
      "dicta-me ya está abierto",
    );
    const pill = container.querySelector(".pill");
    expect(pill).toHaveClass("pill-info");
    expect(pill).not.toHaveClass("pill-error");
    expect(visibility).toEqual([true]);

    elapse(MESSAGE_MS - 1);
    expect(screen.getByRole("status")).toHaveTextContent(
      "dicta-me ya está abierto",
    );
    elapse(1);
    expect(container).toBeEmptyDOMElement();
    expect(visibility).toEqual([true, false]);
  });
});
