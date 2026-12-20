import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useReducer, useRef } from "react";
import {
  AUDIO_LEVEL,
  STATE_CHANGED,
  type AudioLevelPayload,
  type StatePayload,
} from "../ipc/events";
import {
  initialPillState,
  nextPillState,
  viewDuration,
  type PillView,
} from "./pillState";

/**
 * ViewModel de la píldora (RF-05). Escucha los eventos de la sesión y el nivel
 * de audio, oculta los mensajes cuando vencen y es el único que muestra u oculta
 * la ventana, con el comando `set_pill_visible`.
 */
export function usePill(): PillView {
  const [{ view }, dispatch] = useReducer(nextPillState, initialPillState);

  useEffect(() => {
    const listeners = [
      listen<StatePayload>(STATE_CHANGED, (event) => {
        dispatch({ type: "session", payload: event.payload });
      }),
      listen<AudioLevelPayload>(AUDIO_LEVEL, (event) => {
        dispatch({ type: "level", level: event.payload.level });
      }),
    ];
    return () => {
      for (const listener of listeners) {
        void listener.then((unlisten) => {
          unlisten();
        });
      }
    };
  }, []);

  // Cada mensaje nuevo arranca su temporizador y cancela el del anterior.
  useEffect(() => {
    const duration = viewDuration(view);
    if (duration === null) {
      return;
    }
    const timer = setTimeout(() => {
      dispatch({ type: "expired" });
    }, duration);
    return () => {
      clearTimeout(timer);
    };
  }, [view]);

  // Los efectos corren después de actualizar el DOM: la ventana se muestra con
  // la píldora ya dibujada y se oculta cuando ya no queda nada que ver.
  const visible = view.kind !== "hidden";
  const shown = useRef(false);
  useEffect(() => {
    if (visible === shown.current) {
      return;
    }
    shown.current = visible;
    invoke("set_pill_visible", { visible }).catch((error: unknown) => {
      console.error(
        "dicta-me: no se pudo mostrar u ocultar la píldora.",
        error,
      );
    });
  }, [visible]);

  return view;
}
