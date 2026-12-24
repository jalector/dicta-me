import { useState } from "react";
import { closeWelcome } from "../../ipc/commands";
import type { ModelName } from "../../ipc/events";
import { useModels, type ModelsView } from "../../viewmodels/useModels";
import { useSettings } from "../../viewmodels/useSettings";
import { DownloadBar } from "../DownloadBar";
import "../settings/Settings.css";
import { DictationStep } from "./DictationStep";
import { MicrophoneStep } from "./MicrophoneStep";
import { ModelStep } from "./ModelStep";
import "./Welcome.css";

type Step = "model" | "microphone" | "dictation";

/** Ventana de primer arranque (RF-08). Ver ADR 0025. */
export function WelcomeWindow() {
  const view = useSettings();
  const models = useModels(view.applying);
  const [step, setStep] = useState<Step | null>(null);

  // El primer paso se decide una sola vez: si ya hay una descarga en curso, el modelo
  // está elegido.
  if (step === null && models.models !== null) {
    setStep(models.busy ? "microphone" : "model");
  }

  const bar: ModelsView = {
    ...models,
    cancel: () => {
      models.cancel();
      setStep("model");
    },
  };

  return (
    <div className="welcome">
      <main className="welcome-content">
        {view.loadFailed && (
          <p className="settings-error" role="alert">
            No se pudieron leer los ajustes
          </p>
        )}
        {models.failed && (
          <p className="settings-error" role="alert">
            No se pudo leer la lista de modelos
          </p>
        )}
        {step === "model" &&
          view.settings !== null &&
          models.models !== null && (
            <ModelStep
              view={view}
              settings={view.settings}
              models={models}
              list={models.models}
              onNext={() => {
                setStep("microphone");
              }}
            />
          )}
        {step === "microphone" && view.settings !== null && (
          <MicrophoneStep
            view={view}
            microphone={view.settings.microphone}
            onNext={() => {
              setStep("dictation");
            }}
          />
        )}
        {step === "dictation" && view.settings !== null && (
          <DictationStep
            view={view}
            settings={view.settings}
            modelReady={isModelReady(models, view.settings.model)}
            onFinish={() => {
              void closeWelcome();
            }}
          />
        )}
      </main>
      <DownloadBar view={bar} />
    </div>
  );
}

/**
 * La descarga terminó y el modelo de los ajustes está en disco. Sin descarga también
 * puede faltar: se pudo cancelar desde la ventana de ajustes.
 */
function isModelReady(
  { models, download }: ModelsView,
  current: ModelName,
): boolean {
  return (
    download.state === "idle" &&
    (models?.some(({ name, installed }) => name === current && installed) ??
      false)
  );
}
