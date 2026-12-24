import { useEffect, useState } from "react";
import { listMicrophones } from "../ipc/commands";

export interface MicrophonesView {
  /** Micrófonos conectados. `null` mientras no se hayan podido leer. */
  connected: string[] | null;
  /** La última lectura falló. */
  failed: boolean;
}

/**
 * ViewModel de la lista de micrófonos (RF-07). La vuelve a leer cuando la ventana
 * recupera el foco: la persona pudo conectar o quitar uno mientras tanto.
 */
export function useMicrophones(): MicrophonesView {
  const [connected, setConnected] = useState<string[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;
    // Solo cuenta la última lectura, por si dos se cruzan.
    let latest = 0;
    const load = () => {
      latest += 1;
      const request = latest;
      listMicrophones()
        .then((names) => {
          if (active && request === latest) {
            setConnected(names);
            setFailed(false);
          }
        })
        .catch(() => {
          if (active && request === latest) {
            setFailed(true);
          }
        });
    };
    load();
    window.addEventListener("focus", load);
    return () => {
      active = false;
      window.removeEventListener("focus", load);
    };
  }, []);

  return { connected, failed };
}
