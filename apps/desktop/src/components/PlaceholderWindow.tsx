import {
  useCoreVersion,
  type CoreVersionState,
} from "../viewmodels/useCoreVersion";

/** Ventana provisional de M1: muestra la versión del núcleo. Se quita en M4. */
export function PlaceholderWindow() {
  const coreVersion = useCoreVersion();

  return (
    <main className="container">
      <h1>dicta-me</h1>
      <p>{coreVersionText(coreVersion)}</p>
    </main>
  );
}

function coreVersionText(state: CoreVersionState): string {
  switch (state.status) {
    case "loading":
      return "Cargando…";
    case "ready":
      return `Núcleo v${state.version}`;
    case "error":
      return "No se pudo leer la versión del núcleo";
  }
}
