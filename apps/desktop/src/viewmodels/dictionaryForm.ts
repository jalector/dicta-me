// Formulario del diccionario personal (RF-11), como funciones puras. Ver ADR 0023.
import type { Replacement } from "../ipc/commands";

/**
 * Así se ve un salto de línea en el formulario y en la lista: un campo de una línea
 * no puede guardar `\n`.
 */
export const LINE_BREAK = "⏎";

/** Qué falta corregir en cada campo, en español. */
export interface DraftErrors {
  from?: string;
  to?: string;
}

export type DraftResult =
  { ok: true; replacement: Replacement } | { ok: false; errors: DraftErrors };

/** Texto de `to` como se ve en la ventana. */
export function showLineBreaks(to: string): string {
  return to.replace(/\n/g, LINE_BREAK);
}

/**
 * Convierte lo escrito en un reemplazo listo para guardar, o dice qué falta. `others`
 * son las demás entradas: al editar, no incluye la que se edita.
 */
export function parseDraft(
  draft: Replacement,
  others: readonly Replacement[],
): DraftResult {
  const from = draft.from.trim();
  const to = draft.to.trim();

  const errors: DraftErrors = {};
  if (from === "") {
    errors.from = "Escribe la palabra o frase que dictas";
  } else if (others.some((other) => samePhrase(other.from, from))) {
    errors.from = "Esa frase ya está en el diccionario";
  }
  if (to === "") {
    errors.to = "Escribe el texto que la reemplaza";
  }
  if (errors.from !== undefined || errors.to !== undefined) {
    return { ok: false, errors };
  }
  return {
    ok: true,
    replacement: { from, to: to.split(LINE_BREAK).join("\n") },
  };
}

/** El núcleo busca las frases sin distinguir mayúsculas: dos así son la misma. */
function samePhrase(a: string, b: string): boolean {
  return a.toLowerCase() === b.toLowerCase();
}
