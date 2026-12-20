// Preparación común de las pruebas de Vitest.
import "@testing-library/jest-dom/vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(async () => {
  // Sin `globals: true`, Testing Library no limpia el DOM sola entre pruebas.
  cleanup();
  // Al desmontar, los hooks sueltan sus `listen` de Tauri dentro de una promesa.
  // Se deja correr antes de quitar los mocks, que esa limpieza todavía usa.
  await Promise.resolve();
  // Quita los mocks de IPC de Tauri para que no pasen de una prueba a otra.
  clearMocks();
});
