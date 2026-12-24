import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { startupNotice } from "../ipc/commands";
import { APP_NOTICE } from "../ipc/events";

/**
 * Indica si no hay dictado porque otra app usa el atajo. Lo vuelve a preguntar cuando
 * termina un cambio (`applying`) y con cada aviso de la app: el atajo pudo fallar con
 * la ventana ya abierta.
 */
export function useBusyHotkey(applying: boolean): boolean {
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (applying) {
      return;
    }
    let active = true;
    const load = () => {
      startupNotice()
        .then((notice) => {
          if (active) {
            setBusy(notice === "hotkeyUnavailable");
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

  return busy;
}
