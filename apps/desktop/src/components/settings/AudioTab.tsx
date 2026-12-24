import type { SettingsView } from "../../viewmodels/useSettings";
import { MicrophoneSelect } from "./MicrophoneSelect";

/** Pestaña Audio: el micrófono con el que se dicta (RF-07). */
export function AudioTab({ view }: { view: SettingsView }) {
  return <MicrophoneSelect view={view} />;
}
