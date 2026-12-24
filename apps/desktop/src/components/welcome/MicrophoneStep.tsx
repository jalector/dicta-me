import { useId } from "react";
import type { MicTestStatus } from "../../viewmodels/micTest";
import { useMicTest } from "../../viewmodels/useMicTest";
import type { SettingsView } from "../../viewmodels/useSettings";
import { MicrophoneSelect } from "../settings/MicrophoneSelect";
import { StepTitle } from "./StepTitle";

const STATUS_TEXTS: Record<Exclude<MicTestStatus, "failed">, string> = {
  opening: "Di algo en voz alta",
  listening: "Di algo en voz alta",
  silent:
    "No se oye nada. Elige otro micrófono o revisa que no esté silenciado",
  heard: "Te escuchamos bien",
};

interface MicrophoneStepProps {
  view: SettingsView;
  /** El de los ajustes. `null`: predeterminado del sistema. */
  microphone: string | null;
  onNext: () => void;
}

/**
 * Paso 2 del primer arranque: probar el micrófono mientras se descarga el modelo
 * (RF-08). Se puede continuar sin que se oiga nada.
 */
export function MicrophoneStep({
  view,
  microphone,
  onNext,
}: MicrophoneStepProps) {
  const { status, level } = useMicTest(microphone);

  return (
    <div className="welcome-step">
      <StepTitle>Prueba tu micrófono</StepTitle>
      <MicrophoneSelect view={view} />
      <div className="settings-card meter">
        <LevelMeter level={level} />
        {status === "failed" ? (
          <p className="settings-hint settings-error" role="alert">
            No se pudo usar el micrófono. Revisa que Windows permita usarlo a
            las apps de escritorio
          </p>
        ) : (
          <p className="welcome-status" role="status">
            {STATUS_TEXTS[status]}
          </p>
        )}
      </div>
      <p className="settings-hint">
        El audio nunca se guarda ni sale de tu equipo
      </p>
      <div className="welcome-actions">
        <button
          type="button"
          className="settings-button welcome-primary"
          onClick={onNext}
        >
          Continuar
        </button>
      </div>
    </div>
  );
}

/** Medidor de volumen. `level` va de 0 a 1. */
function LevelMeter({ level }: { level: number }) {
  const id = useId();

  return (
    <>
      <span id={id} className="settings-label">
        Volumen
      </span>
      <div
        role="meter"
        className="meter-track"
        aria-labelledby={id}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(level * 100)}
      >
        <div
          className="meter-level"
          style={{ transform: `scaleX(${String(level)})` }}
        />
      </div>
    </>
  );
}
