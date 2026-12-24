import { Pill } from "./components/Pill";
import { SettingsWindow } from "./components/settings/SettingsWindow";

/**
 * Contenido de cada ventana según su etiqueta: los ajustes (RF-07, RF-09) o la
 * píldora flotante (RF-05).
 */
function App({ windowLabel }: { windowLabel: string }) {
  return windowLabel === "settings" ? <SettingsWindow /> : <Pill />;
}

export default App;
