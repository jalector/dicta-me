import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react()],

  // Opciones de Vite para Tauri; solo aplican con `tauri dev` o `tauri build`.
  //
  // 1. Evita que Vite oculte los errores de Rust.
  clearScreen: false,
  // 2. Tauri espera un puerto fijo: falla si ese puerto no está libre.
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    ws: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. Vite no vigila `src-tauri`.
      ignored: ["**/src-tauri/**"],
    },
  },

  // Pruebas de la interfaz con Vitest en un DOM simulado.
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
  },
}));
