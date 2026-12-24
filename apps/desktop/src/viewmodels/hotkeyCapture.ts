// Captura del atajo en los ajustes y el primer arranque (RF-07), como funciones puras. Ver ADR 0023.

/** Lo que se usa de un `KeyboardEvent`. */
export interface KeyInput {
  type: string;
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Teclas pulsadas hasta ahora. `key` es la tecla principal, si ya hay una. */
export interface CaptureState {
  modifiers: string[];
  key: string | null;
}

export type CaptureStep =
  | { kind: "capturing"; state: CaptureState }
  | { kind: "captured"; hotkey: string }
  | { kind: "cancelled" };

export const EMPTY_CAPTURE: CaptureState = { modifiers: [], key: null };

/** Teclas con nombre propio en español. */
const KEY_LABELS: Record<string, string> = {
  Space: "Espacio",
  Enter: "Entrar",
  Tab: "Tabulador",
  Backspace: "Retroceso",
  Insert: "Insertar",
  Delete: "Suprimir",
  Home: "Inicio",
  End: "Fin",
  PageUp: "Re Pág",
  PageDown: "Av Pág",
  ArrowUp: "Flecha arriba",
  ArrowDown: "Flecha abajo",
  ArrowLeft: "Flecha izquierda",
  ArrowRight: "Flecha derecha",
  Pause: "Pausa",
  Escape: "Esc",
};

/**
 * Siguiente paso de la captura. El atajo se completa al soltar la tecla principal:
 * al pulsarla, el atajo nuevo empezaría a grabar mientras sigue presionado.
 */
export function nextCapture(state: CaptureState, input: KeyInput): CaptureStep {
  const modifiers = pressedModifiers(input);
  const key = keyName(input.code);

  if (input.type === "keyup") {
    if (state.key !== null && state.key === key) {
      return {
        kind: "captured",
        hotkey: [...state.modifiers, state.key].join("+"),
      };
    }
    // Con la tecla principal pulsada, soltar antes un modificador no lo quita.
    return {
      kind: "capturing",
      state: state.key === null ? { modifiers, key: null } : state,
    };
  }
  if (key === "Escape" && modifiers.length === 0) {
    return { kind: "cancelled" };
  }
  if (key === null) {
    return {
      kind: "capturing",
      state: state.key === null ? { modifiers, key: null } : state,
    };
  }
  return { kind: "capturing", state: { modifiers, key } };
}

/** Lo que se ve durante la captura, por ejemplo `Ctrl+Alt+…`. */
export function captureLabel({ modifiers, key }: CaptureState): string {
  return [...modifiers, key === null ? "…" : keyLabel(key)].join("+");
}

/** Atajo con la tecla en español: `Ctrl+Alt+Space` → `Ctrl+Alt+Espacio`. */
export function hotkeyLabel(hotkey: string): string {
  return hotkey.split("+").map(keyLabel).join("+");
}

function keyLabel(key: string): string {
  const digit = /^Numpad(\d)$/.exec(key)?.[1];
  return digit === undefined ? (KEY_LABELS[key] ?? key) : `Núm ${digit}`;
}

/** Modificadores pulsados, con los nombres de `settings.json`. */
function pressedModifiers(input: KeyInput): string[] {
  return [
    ...(input.ctrlKey ? ["Ctrl"] : []),
    ...(input.altKey ? ["Alt"] : []),
    ...(input.shiftKey ? ["Shift"] : []),
    ...(input.metaKey ? ["Win"] : []),
  ];
}

/**
 * Nombre de la tecla principal, o `null` si es un modificador o una tecla que no se
 * puede usar. Los símbolos no se pueden usar: Windows los registra por su posición
 * en el teclado de Estados Unidos, y en uno en español el atajo quedaría en otra tecla.
 */
function keyName(code: string): string | null {
  const name = code.replace(/^(?:Key(?=[A-Z]$)|Digit(?=\d$))/, "");
  const usable =
    /^(?:[A-Z\d]|F\d{1,2}|Numpad\d)$/.test(name) || name in KEY_LABELS;
  return usable ? name : null;
}
