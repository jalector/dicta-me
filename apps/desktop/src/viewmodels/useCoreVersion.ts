import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

/** Estado de la lectura de la versión del núcleo. */
export type CoreVersionState =
  | { status: "loading" }
  | { status: "ready"; version: string }
  | { status: "error"; message: string };

/**
 * ViewModel de la ventana provisional: pide la versión del núcleo con el
 * comando de Tauri `core_version`. En `error`, `message` guarda la causa técnica.
 */
export function useCoreVersion(): CoreVersionState {
  const [state, setState] = useState<CoreVersionState>({ status: "loading" });

  useEffect(() => {
    // Evita actualizar el estado si el componente se desmontó antes de la respuesta.
    let active = true;

    invoke<string>("core_version")
      .then((version) => {
        if (active) {
          setState({ status: "ready", version });
        }
      })
      .catch((error: unknown) => {
        if (active) {
          setState({ status: "error", message: describeError(error) });
        }
      });

    return () => {
      active = false;
    };
  }, []);

  return state;
}

function describeError(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  return typeof error === "string" ? error : "Error desconocido";
}
