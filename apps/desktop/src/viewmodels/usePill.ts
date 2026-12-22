import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useReducer, useRef } from "react";
import {
  APP_NOTICE,
  AUDIO_LEVEL,
  STATE_CHANGED,
  type AudioLevelPayload,
  type NoticeName,
  type NoticePayload,
  type StatePayload,
} from "../ipc/events";
import {
  initialPillState,
  nextPillState,
  viewDuration,
  type PillView,
} from "./pillState";

/**
 * ViewModel de la píldora (RF-05). Escucha los eventos de la sesión, el nivel de
 * audio y los avisos de la app, oculta los mensajes cuando vencen y es el único
 * que muestra u oculta la ventana, con el comando `set_pill_visible`.
 */
export function usePill(): PillView {
  const [{ view }, dispatch] = useReducer(nextPillState, initialPillState);

  useEffect(() => {
    // Evita avisar después de desmontar, si `startup_notice` responde tarde.
    let active = true;
    const listeners = [
      listen<StatePayload>(STATE_CHANGED, (event) => {
        dispatch({ type: "session", payload: event.payload });
      }),
      listen<AudioLevelPayload>(AUDIO_LEVEL, (event) => {
        dispatch({ type: "level", level: event.payload.level });
      }),
      listen<NoticePayload>(APP_NOTICE, (event) => {
        dispatch({ type: "notice", notice: event.payload.notice });
      }),
    ];
    // El aviso del arranque puede salir antes de que la píldora escuche: se pide
    // al cargar. Si llega por los dos caminos, solo se reinicia su temporizador.
    invoke<NoticeName | null>("startup_notice")
      .then((notice) => {
        if (active && notice !== null) {
          dispatch({ type: "notice", notice });
        }
      })
      .catch((error: unknown) => {
        console.error(
          "dicta-me: no se pudo leer el aviso del arranque.",
          error,
        );
      });
    return () => {
      active = false;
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
