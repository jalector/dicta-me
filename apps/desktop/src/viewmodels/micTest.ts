// Lógica de la prueba de micrófono del primer arranque (RF-08), como funciones puras.

/** Nivel que cuenta como voz, de 0 a 1. */
export const VOICE_LEVEL = 0.35;
/** Niveles seguidos con voz que confirman el micrófono: unos 250 ms. */
export const VOICE_COUNT = 5;
/** Tiempo sin voz antes de sugerir otro micrófono. */
export const SILENCE_MS = 5000;

export type MicTestStatus =
  /** El micrófono se está abriendo. */
  | "opening"
  /** Abierto, y todavía no se oye una voz. */
  | "listening"
  /** Pasó `SILENCE_MS` sin voz. Sigue escuchando. */
  | "silent"
  /** Ya se oyó una voz. Callar después no lo cambia. */
  | "heard"
  /** El micrófono no abrió. */
  | "failed";

export interface MicTestState {
  status: MicTestStatus;
  /** Último nivel, de 0 a 1. */
  level: number;
  /** Niveles seguidos con voz hasta ahora. */
  streak: number;
}

export type MicTestAction =
  | { type: "opening" }
  | { type: "opened" }
  | { type: "failed" }
  | { type: "level"; level: number }
  | { type: "silence" };

export const initialMicTest: MicTestState = {
  status: "opening",
  level: 0,
  streak: 0,
};

export function nextMicTest(
  state: MicTestState,
  action: MicTestAction,
): MicTestState {
  switch (action.type) {
    case "opening":
      return initialMicTest;
    case "opened":
      return { ...initialMicTest, status: "listening" };
    case "failed":
      return { ...initialMicTest, status: "failed" };
    case "level": {
      // Un nivel que llega sin micrófono abierto es de la prueba anterior.
      if (state.status === "opening" || state.status === "failed") {
        return state;
      }
      const { level } = action;
      const streak = level >= VOICE_LEVEL ? state.streak + 1 : 0;
      const status = streak >= VOICE_COUNT ? "heard" : state.status;
      return { status, level, streak };
    }
    case "silence":
      return state.status === "listening"
        ? { ...state, status: "silent" }
        : state;
  }
}
