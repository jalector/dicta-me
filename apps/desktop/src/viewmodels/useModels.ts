import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import {
  cancelDownload,
  getModels,
  startDownload,
  type ModelInfo,
} from "../ipc/commands";
import {
  MODEL_DOWNLOAD,
  type DownloadPayload,
  type ModelName,
} from "../ipc/events";

/** Nombre y explicación de cada modelo. */
export const MODEL_TEXTS: Record<
  ModelName,
  { label: string; description: string }
> = {
  fast: {
    label: "Rápido",
    description:
      "Responde antes. Recomendado para la mayoría de las computadoras",
  },
  accurate: {
    label: "Preciso",
    description: "Se equivoca menos, pero tarda más en escribir",
  },
};

/** Bytes en megabytes enteros. */
export function megabytes(bytes: number): number {
  return Math.round(bytes / 1_000_000);
}

/** Tamaño del modelo y, si está en disco, su estado: `60 MB · En uso`. */
export function modelStatus(
  { size, installed }: ModelInfo,
  current: boolean,
): string {
  const text = `${String(megabytes(size))} MB`;
  if (!installed) {
    return text;
  }
  return `${text} · ${current ? "En uso" : "Descargado"}`;
}

export interface ModelsView {
  /** `null` mientras se leen por primera vez. */
  models: ModelInfo[] | null;
  /** No se pudieron leer. */
  failed: boolean;
  download: DownloadPayload;
  /** Hay una descarga en curso, o su modelo se está aplicando. */
  busy: boolean;
  /** La persona ya canceló, pero el hilo de la descarga todavía no termina. */
  cancelling: boolean;
  /** Descarga el modelo y cambia a él al terminar. */
  start: (model: ModelName) => void;
  cancel: () => void;
}

/**
 * ViewModel de los modelos y su descarga (RF-07, RF-08). La descarga vive en Rust: aquí
 * solo se muestra, y sigue aunque la ventana se cierre.
 *
 * Los modelos se vuelven a leer al terminar una descarga y cada vez que termina un
 * cambio de ajustes (`applying`), que pudo borrar un modelo dañado.
 */
export function useModels(applying: boolean): ModelsView {
  const [models, setModels] = useState<ModelInfo[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [download, setDownload] = useState<DownloadPayload>({ state: "idle" });
  const [cancelRequested, setCancelRequested] = useState(false);

  useEffect(() => {
    if (applying) {
      return;
    }
    let active = true;
    // Solo cuenta la última lectura, por si dos se cruzan.
    let latest = 0;
    let events = 0;
    const load = () => {
      latest += 1;
      const request = latest;
      const seen = events;
      getModels()
        .then((loaded) => {
          if (!active || request !== latest) {
            return;
          }
          setModels(loaded.models);
          setFailed(false);
          // Un evento que llegó mientras tanto es más nuevo que la respuesta.
          if (events === seen) {
            setDownload(loaded.download);
          }
        })
        .catch(() => {
          if (active && request === latest) {
            setFailed(true);
          }
        });
    };
    const listener = listen<DownloadPayload>(MODEL_DOWNLOAD, ({ payload }) => {
      if (!active) {
        return;
      }
      events += 1;
      setDownload(payload);
      if (payload.state !== "downloading") {
        setCancelRequested(false);
      }
      if (payload.state === "idle" || payload.state === "failed") {
        load();
      }
    });
    // Lee después de empezar a escuchar, para no perder un aviso entre los dos.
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

  return {
    models,
    failed,
    download,
    busy: download.state === "downloading" || download.state === "applying",
    cancelling: cancelRequested && download.state === "downloading",
    start: (model) => {
      setCancelRequested(false);
      startDownload(model).catch(logError);
    },
    cancel: () => {
      setCancelRequested(true);
      cancelDownload().catch(logError);
    },
  };
}

function logError(error: unknown) {
  console.error("dicta-me: no se pudo controlar la descarga.", error);
}
