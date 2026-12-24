import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { copyText, recentHistory } from "../ipc/commands";
import { HISTORY_ADDED, type HistoryPayload } from "../ipc/events";

/** Cuánto dice «Copiado» el botón. */
export const COPIED_MS = 2000;

/** Resultado de la última copia, junto a la entrada que se copió. */
export interface CopyResult {
  createdAt: number;
  ok: boolean;
}

export interface HistoryView {
  /** `null` mientras se lee por primera vez. */
  entries: HistoryPayload[] | null;
  /** No se pudo leer el historial. */
  failed: boolean;
  copyResult: CopyResult | null;
  copy: (entry: HistoryPayload) => void;
}

/**
 * ViewModel del historial (RF-09). Vuelve a leer la lista con cada dictado nuevo: el
 * evento sale después de guardar la entrada.
 */
export function useHistory(): HistoryView {
  const [entries, setEntries] = useState<HistoryPayload[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [copyResult, setCopyResult] = useState<CopyResult | null>(null);

  useEffect(() => {
    let active = true;
    // Solo cuenta la última lectura, por si dos se cruzan.
    let latest = 0;
    const load = () => {
      latest += 1;
      const request = latest;
      recentHistory()
        .then((loaded) => {
          if (active && request === latest) {
            setEntries(loaded);
            setFailed(false);
          }
        })
        .catch(() => {
          if (active && request === latest) {
            setFailed(true);
          }
        });
    };
    const listener = listen(HISTORY_ADDED, load);
    // Lee después de empezar a escuchar, para no perder un dictado entre los dos.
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
  }, []);

  // «Copiado» vuelve a «Copiar» solo. Un error se queda hasta el siguiente intento.
  useEffect(() => {
    if (!copyResult?.ok) {
      return;
    }
    const timer = setTimeout(() => {
      setCopyResult(null);
    }, COPIED_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [copyResult]);

  const copy = ({ text, createdAt }: HistoryPayload) => {
    copyText(text)
      .then(() => {
        setCopyResult({ createdAt, ok: true });
      })
      .catch(() => {
        setCopyResult({ createdAt, ok: false });
      });
  };

  return { entries, failed, copyResult, copy };
}
