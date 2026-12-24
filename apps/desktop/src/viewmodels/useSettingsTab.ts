import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { OPEN_TAB, type OpenTabPayload } from "../ipc/events";

/**
 * ViewModel de las pestañas. Empieza en la que pide la dirección de la ventana, por
 * ejemplo `?tab=history`, y cambia cuando la bandeja pide otra con la ventana ya
 * abierta. Si la pestaña pedida no está en `tabs`, usa la primera.
 */
export function useSettingsTab<Tab extends { id: string }>(
  tabs: readonly [Tab, ...Tab[]],
): [Tab, (id: string) => void] {
  const [requested, setRequested] = useState<string | null>(() =>
    new URLSearchParams(window.location.search).get("tab"),
  );

  useEffect(() => {
    const listener = listen<OpenTabPayload>(OPEN_TAB, (event) => {
      setRequested(event.payload.tab);
    });
    return () => {
      void listener.then((unlisten) => {
        unlisten();
      });
    };
  }, []);

  return [tabs.find(({ id }) => id === requested) ?? tabs[0], setRequested];
}
