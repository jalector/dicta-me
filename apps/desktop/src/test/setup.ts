// Preparación común de las pruebas de Vitest.
import "@testing-library/jest-dom/vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(() => {
  // Sin `globals: true`, Testing Library no limpia el DOM sola entre pruebas.
  cleanup();
  // Quita los mocks de IPC de Tauri para que no pasen de una prueba a otra.
  clearMocks();
});
