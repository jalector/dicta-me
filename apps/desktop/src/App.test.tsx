import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("rnf06_renders_app_title", async () => {
    mockIPC((cmd) => (cmd === "core_version" ? "0.1.0" : undefined));

    render(<App />);

    expect(
      screen.getByRole("heading", { name: "dicta-me" }),
    ).toBeInTheDocument();
    // Espera la respuesta del comando para no dejar actualizaciones pendientes.
    expect(await screen.findByText("Núcleo v0.1.0")).toBeInTheDocument();
  });
});
