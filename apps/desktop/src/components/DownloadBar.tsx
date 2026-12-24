import { useId } from "react";
import type { DownloadErrorName } from "../ipc/events";
import { megabytes, type ModelsView } from "../viewmodels/useModels";

const ERROR_MESSAGES: Record<DownloadErrorName, string> = {
  network: "Se cortó la descarga. Revisa tu conexión a internet",
  storage: "No se pudo guardar el modelo. Revisa que haya espacio en el disco",
  checksum: "El archivo llegó dañado. Hay que descargarlo otra vez",
};

/** Avance de la descarga, con Cancelar, o su error, con Reintentar (RF-08). */
export function DownloadBar({ view }: { view: ModelsView }) {
  const id = useId();
  const { download, cancelling, start, cancel } = view;

  switch (download.state) {
    case "idle":
      return null;
    case "downloading": {
      const { downloaded, total } = download;
      return (
        <div className="settings-card download">
          <label htmlFor={id}>
            {cancelling
              ? "Cancelando…"
              : `Descargando el modelo: ${String(megabytes(downloaded))} de ${String(megabytes(total))} MB`}
          </label>
          <div className="settings-row">
            <progress
              id={id}
              className="download-progress"
              // Si los archivos ya estaban, no hay nada que medir.
              {...(total > 0 && { max: total, value: downloaded })}
            />
            <button
              type="button"
              className="settings-button"
              disabled={cancelling}
              onClick={cancel}
            >
              Cancelar
            </button>
          </div>
        </div>
      );
    }
    case "applying":
      return (
        <div className="settings-card download">
          <label htmlFor={id}>Preparando el modelo…</label>
          <progress id={id} className="download-progress" />
        </div>
      );
    case "failed": {
      const { model, error } = download;
      return (
        <div className="settings-card download">
          <div className="settings-row">
            <p className="settings-hint settings-error" role="alert">
              {ERROR_MESSAGES[error]}
            </p>
            <button
              type="button"
              className="settings-button"
              onClick={() => {
                start(model);
              }}
            >
              Reintentar
            </button>
          </div>
        </div>
      );
    }
  }
}
