import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { OPEN_TAB, type OpenTabName } from "../../ipc/events";
import { SettingsWindow } from "./SettingsWindow";

beforeEach(() => {
  mockIPC(
    (cmd) => {
      switch (cmd) {
        case "get_settings":
          return {
            hotkey: "Ctrl+Alt+Space",
            mode: "hold",
            microphone: null,
            model: "fast",
            dictionary: [],
          };
        case "recent_history":
          return [];
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  window.history.replaceState(null, "", "/");
});

async function openTab(tab: OpenTabName) {
  await act(async () => {
    await emit(OPEN_TAB, { tab });
  });
}

function selectedTab() {
  return screen.getByRole("tab", { selected: true }).textContent;
}

describe("SettingsWindow", () => {
  it("rf07_open_tab_event_changes_tab", async () => {
    // Historial, en la bandeja, abrió la ventana.
    window.history.replaceState(null, "", "/index.html?tab=history");
    render(<SettingsWindow />);
    await act(async () => {});
    expect(selectedTab()).toBe("Historial");
    expect(screen.getByText("Todavía no hay dictados")).toBeInTheDocument();

    await openTab("general");
    expect(selectedTab()).toBe("General");
    expect(screen.getByText("Atajo para dictar")).toBeInTheDocument();

    await openTab("history");
    expect(selectedTab()).toBe("Historial");
  });
});
