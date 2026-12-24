import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { STATE_CHANGED } from "./ipc/events";

let commands: string[];

beforeEach(() => {
  commands = [];
  mockIPC(
    (cmd) => {
      commands.push(cmd);
      // El arranque salió bien, así que no hay aviso, y el historial está vacío.
      return cmd === "recent_history" ? [] : null;
    },
    { shouldMockEvents: true },
  );
});

describe("App", () => {
  it("rf05_app_shows_nothing_until_dictation", async () => {
    const { container } = render(<App windowLabel="pill" />);
    // Deja responder a `startup_notice`.
    await act(async () => {});

    expect(commands).toContain("startup_notice");
    expect(container).toBeEmptyDOMElement();
    // La ventana sigue oculta: nadie pidió mostrarla.
    expect(commands).not.toContain("set_pill_visible");
  });

  it("rf05_pill_window_does_not_render_settings", async () => {
    const pill = render(<App windowLabel="pill" />);
    await act(async () => {});

    expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
    expect(commands).not.toContain("recent_history");
    pill.unmount();

    // La misma página dibuja los ajustes, y no la píldora, en su ventana.
    commands = [];
    render(<App windowLabel="settings" />);
    await act(async () => {});

    expect(screen.getByRole("tablist")).toBeInTheDocument();
    // Un dictado mueve la píldora, pero no desde esta ventana.
    await act(async () => {
      await emit(STATE_CHANGED, { state: "recording", error: null });
    });
    expect(commands).not.toContain("set_pill_visible");
  });
});
