import { Pill } from "./components/Pill";
import { SettingsWindow } from "./components/settings/SettingsWindow";
import { WelcomeWindow } from "./components/welcome/WelcomeWindow";

/**
 * Contenido de cada ventana según su etiqueta: los ajustes (RF-07, RF-09), el primer
 * arranque (RF-08) o la píldora flotante (RF-05).
 */
function App({ windowLabel }: { windowLabel: string }) {
  switch (windowLabel) {
    case "settings":
      return <SettingsWindow />;
    case "welcome":
      return <WelcomeWindow />;
    default:
      return <Pill />;
  }
}

export default App;
