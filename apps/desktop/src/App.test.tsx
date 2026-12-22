import { mockIPC } from "@tauri-apps/api/mocks";
import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("rf05_app_shows_nothing_until_dictation", async () => {
    const commands: string[] = [];
    mockIPC(
      (cmd) => {
        commands.push(cmd);
        // El arranque salió bien: no hay aviso.
        return null;
      },
      { shouldMockEvents: true },
    );

    const { container } = render(<App />);
    // Deja responder a `startup_notice`.
    await act(async () => {});

    expect(commands).toContain("startup_notice");
    expect(container).toBeEmptyDOMElement();
    // La ventana sigue oculta: nadie pidió mostrarla.
    expect(commands).not.toContain("set_pill_visible");
  });
});
