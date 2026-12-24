import { useId, useState } from "react";
import type { ModelInfo, SettingsPayload } from "../../ipc/commands";
import type { ModelName } from "../../ipc/events";
import {
  MODEL_TEXTS,
  modelStatus,
  type ModelsView,
} from "../../viewmodels/useModels";
import type { SettingsView } from "../../viewmodels/useSettings";
import { FieldMessage } from "../settings/FieldMessage";
import { StepTitle } from "./StepTitle";

interface ModelStepProps {
  view: SettingsView;
  settings: SettingsPayload;
  models: ModelsView;
  list: readonly ModelInfo[];
  /** El modelo ya se está descargando, o ya se puede usar. */
  onNext: () => void;
}

/** Paso 1 del primer arranque: elegir el modelo y descargarlo (RF-08). */
export function ModelStep({
  view,
  settings,
  models,
  list,
  onNext,
}: ModelStepProps) {
  const [chosen, setChosen] = useState<ModelName | null>(null);
  const explanation = useId();

  const selected = chosen ?? suggestedModel(list, settings.model);
  const model = list.find(({ name }) => name === selected);
  const disabled = models.busy || view.applying;

  const submit = async () => {
    if (model?.installed) {
      if (await view.changeModel(selected)) {
        onNext();
      }
      return;
    }
    models.start(selected);
    onNext();
  };

  return (
    <form
      className="welcome-step"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <StepTitle>Te damos la bienvenida a dicta-me</StepTitle>
      <p id={explanation} className="settings-hint">
        Elige el modelo que convierte tu voz en texto. Se descarga una sola vez
        y después todo funciona sin internet
      </p>
      <div
        className="settings-list"
        role="radiogroup"
        aria-labelledby={explanation}
      >
        {list.map((item) => (
          <ModelOption
            key={item.name}
            model={item}
            checked={item.name === selected}
            disabled={disabled}
            onChoose={setChosen}
          />
        ))}
      </div>
      <FieldMessage view={view} field="model" />
      <div className="welcome-actions">
        <button
          type="submit"
          className="settings-button welcome-primary"
          disabled={disabled}
        >
          {submitLabel(model)}
        </button>
      </div>
    </form>
  );
}

interface ModelOptionProps {
  model: ModelInfo;
  checked: boolean;
  disabled: boolean;
  onChoose: (model: ModelName) => void;
}

function ModelOption({ model, checked, disabled, onChoose }: ModelOptionProps) {
  const { label, description } = MODEL_TEXTS[model.name];
  const id = useId();

  return (
    <label className="settings-card model">
      <input
        type="radio"
        name="model"
        className="model-radio"
        aria-labelledby={`${id}-name`}
        aria-describedby={`${id}-description ${id}-status`}
        checked={checked}
        disabled={disabled}
        onChange={() => {
          onChoose(model.name);
        }}
      />
      <span className="model-text">
        <span id={`${id}-name`} className="model-name">
          {label}
        </span>
        <span id={`${id}-description`} className="settings-hint">
          {description}
        </span>
        {/* Aquí ninguno está en uso: la app todavía no puede dictar. */}
        <span id={`${id}-status`}>{modelStatus(model, false)}</span>
      </span>
    </label>
  );
}

/** El modelo que tiene una descarga a medias o, si no hay, el de los ajustes. */
function suggestedModel(
  list: readonly ModelInfo[],
  saved: ModelName,
): ModelName {
  const isPartial = (model: ModelInfo) => model.partial > 0;
  const suggested =
    list.find((model) => model.name === saved && isPartial(model)) ??
    list.find(isPartial);
  return suggested?.name ?? saved;
}

function submitLabel(model: ModelInfo | undefined): string {
  if (model?.installed) {
    return "Usar este modelo";
  }
  return model !== undefined && model.partial > 0
    ? "Continuar descarga"
    : "Descargar";
}
