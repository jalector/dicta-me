// Pruebas de extremo a extremo con WebdriverIO y tauri-driver (ADR 0026). Solo en Windows:
// `pnpm e2e:build` compila la copia de prueba y `pnpm e2e` corre las pruebas.
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import path from "node:path";
import { APP, powershell, prepareData, requireTestCopy } from "./app";

const PORT = 4444;

let driver: ChildProcess | undefined;

/** Cierra tauri-driver y el msedgedriver que abrió. */
function stopDriver(): void {
  if (driver?.pid !== undefined && driver.exitCode === null) {
    spawnSync("taskkill", ["/PID", String(driver.pid), "/T", "/F"]);
  }
  driver = undefined;
}

export const config: WebdriverIO.Config = {
  runner: "local",
  tsConfigPath: path.join(import.meta.dirname, "tsconfig.json"),
  specs: ["./*.e2e.ts"],
  // Las pruebas comparten el teclado, el portapapeles y la carpeta de datos.
  maxInstances: 1,
  hostname: "127.0.0.1",
  port: PORT,
  // `tauri:options` es de tauri-driver, y WebdriverIO no conoce su tipo.
  capabilities: [
    { "tauri:options": { application: APP } } as WebdriverIO.Capabilities,
  ],
  logLevel: "warn",
  framework: "mocha",
  mochaOpts: { ui: "bdd", timeout: 60_000 },
  reporters: ["spec"],

  onPrepare() {
    requireTestCopy();
    const nativeDriver = powershell([
      "-File",
      path.join(import.meta.dirname, "driver.ps1"),
    ]).trim();
    driver = spawn(
      "tauri-driver",
      ["--port", String(PORT), "--native-driver", nativeDriver],
      { stdio: "ignore" },
    );
    driver.on("error", (error) => {
      console.error(
        `No se pudo abrir tauri-driver (${error.message}). El README dice cómo instalarlo.`,
      );
    });
    // También si WebdriverIO termina antes de `onComplete`.
    process.on("exit", stopDriver);
  },

  // Antes de abrir la app: lee los ajustes al arrancar.
  beforeSession(_config, _capabilities, specs) {
    const toggle = specs.some((spec) => spec.includes("dictation-toggle"));
    prepareData(toggle ? "toggle" : "hold");
  },

  onComplete: stopDriver,
};
