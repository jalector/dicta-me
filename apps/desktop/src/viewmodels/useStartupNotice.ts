import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { startupNotice } from "../ipc/commands";
import { APP_NOTICE, type NoticeName } from "../ipc/events";

/**
 * Motivo por el que no hay dictado, o `null` si funciona o si solo falta el modelo. Lo
 * vuelve a preguntar cuando termina un cambio (`applying`) y con cada aviso de la app:
 * el atajo pudo fallar con la ventana ya abierta.
 */
export function useStartupNotice(applying: boolean): NoticeName | null {
  const [notice, setNotice] = useState<NoticeName | null>(null);

  useEffect(() => {
    if (applying) {
      return;
    }
    let active = true;
    const load = () => {
      startupNotice()
        .then((current) => {
          if (active) {
            setNotice(current);
          }
        })
        .catch(() => {
          // Sin respuesta se queda lo último que se supo; la píldora ya avisó.
        });
    };
    const listener = listen(APP_NOTICE, load);
    // Pregunta después de empezar a escuchar, para no perder un aviso entre los dos.
    void listener.then(() => {
      if (active) {
        load();
      }
    });
    return () => {
      active = false;
      void listener.then((unlisten) => {
        unlisten();
      });
    };
  }, [applying]);

  return notice;
}
