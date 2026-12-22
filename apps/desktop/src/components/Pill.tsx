import "./Pill.css";
import type { PillView } from "../viewmodels/pillState";
import { usePill } from "../viewmodels/usePill";
import { Wave } from "./Wave";

/**
 * Píldora flotante (RF-05): muestra el estado del dictado. Oculta no dibuja
 * nada, así que no deja animaciones corriendo (RNF-05).
 */
export function Pill() {
  const view = usePill();

  if (view.kind === "hidden") {
    return null;
  }
  return (
    <div className="pill-frame">
      <div className={`pill pill-${view.kind}`}>
        {view.kind === "listening" && <Wave levels={view.levels} />}
        <span className="pill-text" role="status">
          {pillText(view)}
        </span>
      </div>
    </div>
  );
}

function pillText(view: Exclude<PillView, { kind: "hidden" }>): string {
  switch (view.kind) {
    case "listening":
      return "Escuchando";
    case "transcribing":
      return "Transcribiendo";
    case "done":
      return "Listo";
    case "error":
    case "info":
      return view.message;
  }
}
