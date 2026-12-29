import { useEffect, useState } from "react";
import { getAutostart, setAutostart } from "../ipc/commands";

export interface AutostartView {
  /**
   * Lo que dice Windows, con el cambio en curso ya puesto. `null` mientras no se haya
   * podido leer.
   */
  enabled: boolean | null;
  /** El último cambio falló. */
  failed: boolean;
  change: (enabled: boolean) => void;
}

/**
 * ViewModel del inicio con Windows (RF-07, ADR 0031). Windows es la única fuente de
 * verdad. Vuelve a leer el valor después de cada cambio y cuando la ventana recupera el
 * foco: la persona pudo cambiarlo en el Administrador de tareas.
 */
export function useAutostart(): AutostartView {
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [changing, setChanging] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    // Durante un cambio propio se ve el valor nuevo. Al terminar se lee otra vez.
    if (changing) {
      return;
    }
    let active = true;
    // Solo cuenta la última lectura, por si dos se cruzan.
    let latest = 0;
    const load = () => {
      latest += 1;
      const request = latest;
      getAutostart()
        .then((current) => {
          if (active && request === latest) {
            setEnabled(current);
          }
        })
        .catch(() => {
          // Sin respuesta se queda lo último que se supo.
        });
    };
    load();
    window.addEventListener("focus", load);
    return () => {
      active = false;
      window.removeEventListener("focus", load);
    };
  }, [changing]);

  const change = (value: boolean) => {
    // Un segundo clic durante un cambio podría aplicarse antes que el primero.
    if (changing) {
      return;
    }
    setChanging(true);
    setFailed(false);
    setEnabled(value);
    setAutostart(value)
      .then(setEnabled)
      .catch(() => {
        setFailed(true);
        setEnabled(enabled);
      })
      .finally(() => {
        setChanging(false);
      });
  };

  return { enabled, failed, change };
}
