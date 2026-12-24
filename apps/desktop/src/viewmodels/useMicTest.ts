import { listen } from "@tauri-apps/api/event";
import { useEffect, useReducer, useRef } from "react";
import { startMicTest, stopMicTest } from "../ipc/commands";
import { MICROPHONE_LEVEL, type AudioLevelPayload } from "../ipc/events";
import {
  initialMicTest,
  nextMicTest,
  SILENCE_MS,
  type MicTestState,
} from "./micTest";

/**
 * ViewModel de la prueba de micrófono (RF-08). El micrófono está abierto mientras el
 * componente existe, y al cambiar `microphone` la prueba empieza otra vez. `null` es el
 * predeterminado del sistema.
 */
export function useMicTest(microphone: string | null): MicTestState {
  const [state, dispatch] = useReducer(nextMicTest, initialMicTest);
  // Tauri no garantiza el orden de dos comandos a la vez: cada uno espera al anterior.
  // Si no, cerrar podría llegar antes que abrir y dejar el micrófono abierto.
  const queue = useRef(Promise.resolve());

  useEffect(() => {
    let active = true;
    const enqueue = (command: () => Promise<void>) => {
      queue.current = queue.current.then(command);
    };
    dispatch({ type: "opening" });
    const listener = listen<AudioLevelPayload>(
      MICROPHONE_LEVEL,
      ({ payload }) => {
        if (active) {
          dispatch({ type: "level", level: payload.level });
        }
      },
    );
    enqueue(async () => {
      // La prueba ya terminó mientras esperaba su turno.
      if (!active) {
        return;
      }
      const opened = await startMicTest(microphone).then(
        () => true,
        () => false,
      );
      // React cambia `active` durante la espera, y TypeScript no lo ve.
      if (active as boolean) {
        dispatch({ type: opened ? "opened" : "failed" });
      }
    });
    return () => {
      active = false;
      void listener.then((unlisten) => {
        unlisten();
      });
      enqueue(() =>
        stopMicTest().catch((error: unknown) => {
          console.error("dicta-me: no se pudo cerrar el micrófono.", error);
        }),
      );
    };
  }, [microphone]);

  const { status } = state;
  useEffect(() => {
    if (status !== "listening") {
      return;
    }
    const timer = setTimeout(() => {
      dispatch({ type: "silence" });
    }, SILENCE_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [status]);

  return state;
}
