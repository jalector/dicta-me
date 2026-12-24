import { useRef, type ComponentType, type KeyboardEvent } from "react";
import { useSettings, type SettingsView } from "../../viewmodels/useSettings";
import { useSettingsTab } from "../../viewmodels/useSettingsTab";
import { AudioTab } from "./AudioTab";
import { DictionaryTab } from "./DictionaryTab";
import { GeneralTab } from "./GeneralTab";
import { HistoryTab } from "./HistoryTab";
import { ModelTab } from "./ModelTab";
import "./Settings.css";

interface TabDefinition {
  id: string;
  label: string;
  Panel: ComponentType<{ view: SettingsView }>;
}

/** Pestañas en orden. La primera es la que se abre por defecto. */
const TABS: readonly [TabDefinition, ...TabDefinition[]] = [
  { id: "general", label: "General", Panel: GeneralTab },
  { id: "audio", label: "Audio", Panel: AudioTab },
  { id: "model", label: "Modelo", Panel: ModelTab },
  { id: "dictionary", label: "Diccionario", Panel: DictionaryTab },
  { id: "history", label: "Historial", Panel: HistoryTab },
];

/** Ventana de ajustes e historial (RF-07, RF-08, RF-09, RF-11). */
export function SettingsWindow() {
  const [selected, select] = useSettingsTab(TABS);
  // Vive aquí, y no en cada pestaña, para no perder un cambio en curso al cambiar de
  // pestaña.
  const view = useSettings();
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const { Panel } = selected;

  // Las flechas, Inicio y Fin cambian de pestaña; Tab pasa a su contenido.
  const onKeyDown = (event: KeyboardEvent) => {
    const last = TABS.length - 1;
    const current = TABS.indexOf(selected);
    const target = {
      ArrowLeft: current === 0 ? last : current - 1,
      ArrowRight: current === last ? 0 : current + 1,
      Home: 0,
      End: last,
    }[event.key];
    const tab = target === undefined ? undefined : TABS[target];
    if (tab === undefined) {
      return;
    }
    event.preventDefault();
    select(tab.id);
    buttons.current.get(tab.id)?.focus();
  };

  return (
    <div className="settings">
      <div
        className="settings-tabs"
        role="tablist"
        aria-label="Ajustes e historial"
        onKeyDown={onKeyDown}
      >
        {TABS.map((tab) => (
          <button
            key={tab.id}
            ref={(button) => {
              if (button) {
                buttons.current.set(tab.id, button);
              }
            }}
            type="button"
            role="tab"
            id={`tab-${tab.id}`}
            className="settings-tab"
            aria-selected={tab === selected}
            aria-controls="settings-panel"
            tabIndex={tab === selected ? 0 : -1}
            onClick={() => {
              select(tab.id);
            }}
          >
            {tab.label}
          </button>
        ))}
      </div>
      <main
        className="settings-panel"
        role="tabpanel"
        id="settings-panel"
        aria-labelledby={`tab-${selected.id}`}
      >
        {view.loadFailed && selected.id !== "history" && (
          <p className="settings-error" role="alert">
            No se pudieron leer los ajustes
          </p>
        )}
        <Panel view={view} />
        {view.waiting && (
          <p className="settings-waiting" role="status">
            Se aplicará al terminar el dictado en curso
          </p>
        )}
      </main>
    </div>
  );
}
