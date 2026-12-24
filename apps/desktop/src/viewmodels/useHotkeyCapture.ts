import { useState } from "react";
import {
  captureLabel,
  EMPTY_CAPTURE,
  nextCapture,
  type CaptureState,
  type KeyInput,
} from "./hotkeyCapture";

export interface HotkeyCapture {
  /** Teclas pulsadas hasta ahora, o `null` si no se está capturando. */
  label: string | null;
  start: () => void;
  cancel: () => void;
  onKey: (input: KeyInput) => void;
}

/** ViewModel de la captura del atajo. Llama a `onCaptured` al completarla. */
export function useHotkeyCapture(
  onCaptured: (hotkey: string) => void,
): HotkeyCapture {
  const [state, setState] = useState<CaptureState | null>(null);

  return {
    label: state && captureLabel(state),
    start: () => {
      setState(EMPTY_CAPTURE);
    },
    cancel: () => {
      setState(null);
    },
    onKey: (input) => {
      if (state === null) {
        return;
      }
      const step = nextCapture(state, input);
      setState(step.kind === "capturing" ? step.state : null);
      if (step.kind === "captured") {
        onCaptured(step.hotkey);
      }
    },
  };
}
