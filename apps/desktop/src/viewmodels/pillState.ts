import type {
  NoticeName,
  SessionErrorName,
  SessionStateName,
  StatePayload,
} from "../ipc/events";

/** Lo que dibuja la píldora (RF-05). */
export type PillView =
  | { kind: "hidden" }
  | { kind: "listening"; levels: number[] } // los últimos 24 niveles
  | { kind: "transcribing" }
  | { kind: "done" }
  | { kind: "error"; message: string }
  | { kind: "info"; message: string };

/** Cuánto se ve «Listo» después de pegar. */
export const DONE_MS = 1000;
/** Cuánto se ve un error o un aviso. */
export const MESSAGE_MS = 4000;
/** Niveles que dibuja la onda. */
export const WAVE_LEVELS = 24;

/** Estado del ViewModel de la píldora. */
export interface PillState {
  view: PillView;
  /** Último estado que avisó la sesión: decide si `idle` muestra «Listo». */
  session: SessionStateName;
}

/** Algo que le llega a la píldora. */
export type PillInput =
  | { type: "session"; payload: StatePayload }
  | { type: "level"; level: number }
  /** Aviso de la app, por evento o al cargar. */
  | { type: "notice"; notice: NoticeName }
  /** Venció el temporizador del mensaje que se ve. */
  | { type: "expired" };

const HIDDEN: PillView = { kind: "hidden" };

const ERROR_MESSAGES: Record<SessionErrorName, string> = {
  microphone: "No se pudo usar el micrófono",
  noSpeech: "No se reconoció ninguna voz",
  transcription: "No se pudo transcribir el audio",
  paste: "No se pudo pegar. El texto está en el historial",
};

const NOTICE_VIEWS: Record<NoticeName, PillView> = {
  cpuUnsupported: {
    kind: "error",
    message: "Sin dictado: este procesador no es compatible",
  },
  hotkeyUnavailable: {
    kind: "error",
    message: "Sin dictado: el atajo no está disponible",
  },
  startFailed: { kind: "error", message: "Sin dictado: no se pudo iniciar" },
  // No es un error: la app ya corre y el dictado sigue disponible.
  alreadyRunning: { kind: "info", message: "dicta-me ya está abierto" },
  modelReady: {
    kind: "info",
    message: "El modelo está listo. Ya puedes dictar",
  },
  downloadFailed: {
    kind: "error",
    message: "No se pudo descargar el modelo. Reintenta en Ajustes",
  },
};

export const initialPillState: PillState = { view: HIDDEN, session: "idle" };

/**
 * Siguiente estado de la píldora. Si la vista no cambia, conserva el mismo
 * objeto: así el temporizador del mensaje que se ve sigue corriendo.
 */
export function nextPillState(state: PillState, input: PillInput): PillState {
  switch (input.type) {
    case "session":
      return {
        view: viewForSession(state, input.payload),
        session: input.payload.state,
      };
    case "level":
      if (state.view.kind !== "listening") {
        return state;
      }
      return {
        ...state,
        view: {
          kind: "listening",
          levels: [...state.view.levels, input.level].slice(-WAVE_LEVELS),
        },
      };
    case "notice":
      // Un aviso no interrumpe un dictado en curso.
      if (
        state.view.kind === "listening" ||
        state.view.kind === "transcribing"
      ) {
        return state;
      }
      // Un objeto nuevo arranca su temporizador, aunque repita el aviso.
      return { ...state, view: { ...NOTICE_VIEWS[input.notice] } };
    case "expired":
      return viewDuration(state.view) === null
        ? state
        : { ...state, view: HIDDEN };
  }
}

/** Cuánto dura `view` antes de ocultarse, o `null` si no vence sola. */
export function viewDuration(view: PillView): number | null {
  switch (view.kind) {
    case "done":
      return DONE_MS;
    case "error":
    case "info":
      return MESSAGE_MS;
    default:
      return null;
  }
}

function viewForSession(state: PillState, payload: StatePayload): PillView {
  switch (payload.state) {
    case "recording":
      // Reemplaza cualquier mensaje: su temporizador se cancela.
      return { kind: "listening", levels: [] };
    case "transcribing":
    case "inserting":
      // Pegar dura unos 250 ms: un texto aparte solo parpadearía.
      return state.view.kind === "transcribing"
        ? state.view
        : { kind: "transcribing" };
    case "idle":
      // Después de un error, el mensaje sigue hasta que vence.
      return state.session === "inserting" ? { kind: "done" } : state.view;
    case "error":
      return { kind: "error", message: ERROR_MESSAGES[payload.error] };
    case "paused":
      return state.view;
  }
}
