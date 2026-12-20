import { mockIPC } from "@tauri-apps/api/mocks";
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("rf05_app_shows_nothing_until_dictation", () => {
    const commands: string[] = [];
    mockIPC(
      (cmd) => {
        commands.push(cmd);
      },
      { shouldMockEvents: true },
    );

    const { container } = render(<App />);

    expect(container).toBeEmptyDOMElement();
    // La ventana sigue oculta: nadie pidió mostrarla.
    expect(commands).not.toContain("set_pill_visible");
  });
});
