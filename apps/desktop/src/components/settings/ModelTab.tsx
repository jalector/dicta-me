import type { ModelInfo } from "../../ipc/commands";
import {
  megabytes,
  MODEL_TEXTS,
  useModels,
  type ModelsView,
} from "../../viewmodels/useModels";
import { useWaiting, type SettingsView } from "../../viewmodels/useSettings";
import { DownloadBar } from "../DownloadBar";
import { FieldMessage } from "./FieldMessage";

/** Pestaña Modelo: cambiar de modelo (RF-07) y descargar el que falta (RF-08). */
export function ModelTab({ view }: { view: SettingsView }) {
  const models = useModels(view.applying);
  const waiting = useWaiting(models.download.state === "applying");

  if (view.settings === null) {
    return null;
  }
  const current = view.settings.model;
  return (
    <>
      {models.failed && (
        <p className="settings-error" role="alert">
          No se pudo leer la lista de modelos
        </p>
      )}
      <ul className="settings-list" aria-label="Modelos">
        {models.models?.map((model) => (
          <ModelItem
            key={model.name}
            model={model}
            current={model.name === current}
            view={view}
            models={models}
          />
        ))}
      </ul>
      <FieldMessage view={view} field="model" />
      <DownloadBar view={models} />
      {waiting && (
        <p className="settings-waiting" role="status">
          Se aplicará al terminar el dictado en curso
        </p>
      )}
    </>
  );
}

interface ModelItemProps {
  model: ModelInfo;
  /** Es el modelo de los ajustes, aunque falte su archivo. */
  current: boolean;
  view: SettingsView;
  models: ModelsView;
}

function ModelItem({ model, current, view, models }: ModelItemProps) {
  const { name, size, installed, partial } = model;
  const { label, description } = MODEL_TEXTS[name];
  const id = `model-${name}`;

  const states = [`${String(megabytes(size))} MB`];
  if (installed) {
    states.push(current ? "En uso" : "Descargado");
  }
  const download = partial > 0 ? "Continuar descarga" : "Descargar y usar";

  return (
    <li className="settings-card model">
      <div className="model-text">
        <h2 id={id} className="model-name">
          {label}
        </h2>
        <p className="settings-hint">{description}</p>
        <p className="model-size">{states.join(" · ")}</p>
      </div>
      {!(installed && current) && (
        <button
          type="button"
          className="settings-button"
          aria-describedby={id}
          disabled={models.busy || view.applying}
          onClick={() => {
            if (installed) {
              view.changeModel(name);
            } else {
              models.start(name);
            }
          }}
        >
          {installed ? "Usar" : download}
        </button>
      )}
    </li>
  );
}
