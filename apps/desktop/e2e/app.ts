// Preparación y control de la copia de prueba de dicta-me (ADR 0026).
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { browser } from "@wdio/globals";
import type { DictationMode } from "../src/ipc/commands";
import type { HistoryPayload } from "../src/ipc/events";

declare global {
  interface Window {
    /** Textos que mostró la píldora, en orden. Los guarda {@link recordPill}. */
    pillTexts: string[];
    __TAURI_INTERNALS__: {
      invoke: (command: string, args: object) => Promise<unknown>;
    };
  }
}

/** Frase del audio fijo que Whisper siempre reconoce igual. */
export const PHRASE = "en un lugar de la mancha";

const REPOSITORY = path.resolve(import.meta.dirname, "../../..");
const IDENTIFIER = "io.github.jalector.dictame";
const TEST_IDENTIFIER = `${IDENTIFIER}.e2e`;
/** Campo donde se pega el texto, por su etiqueta. */
const FIELD = "aria/Reemplazar por";
const MODELS = ["ggml-base-q5_1.bin", "ggml-silero-v6.2.0.bin"];

/** Lo que deja `pnpm e2e:build`. */
export const APP = path.join(REPOSITORY, "target/release/dicta-desktop.exe");

const APP_DATA = process.env.APPDATA ?? "";
const DATA_DIR = path.join(APP_DATA, TEST_IDENTIFIER);
const HISTORY = path.join(DATA_DIR, "history.json");

/**
 * Falla si `APP` no es la copia de prueba. La app normal se compila en la misma ruta, y
 * las pruebas usarían los ajustes, el historial y el micrófono de la persona.
 */
export function requireTestCopy(): void {
  if (!fs.existsSync(APP) || !fs.readFileSync(APP).includes(TEST_IDENTIFIER)) {
    throw new Error(
      `${APP} no es la copia de prueba. Compílala con: pnpm --dir apps/desktop e2e:build`,
    );
  }
}

/** Deja la carpeta de datos de la copia de prueba lista para abrirla en `mode`. */
export function prepareData(mode: DictationMode): void {
  const models = path.join(DATA_DIR, "models");
  fs.mkdirSync(models, { recursive: true });
  for (const model of MODELS) {
    const source = path.join(APP_DATA, IDENTIFIER, "models", model);
    const target = path.join(models, model);
    if (!fs.existsSync(target)) {
      fs.copyFileSync(source, target);
    }
  }
  fs.copyFileSync(
    path.join(
      REPOSITORY,
      "crates/dicta-adapters/tests/fixtures/quijote-10s.wav",
    ),
    path.join(DATA_DIR, "e2e.wav"),
  );
  fs.writeFileSync(
    path.join(DATA_DIR, "settings.json"),
    JSON.stringify({
      version: 1,
      // El mismo atajo que pulsa `keys.ps1`.
      hotkey: "Ctrl+Alt+F11",
      mode,
      microphone: null,
      model: "fast",
      dictionary: [],
    }),
  );
  fs.rmSync(HISTORY, { force: true });
}

/** Dirige los comandos de WebDriver a la ventana con esa etiqueta, cuando exista. */
export async function switchTo(label: "pill" | "settings"): Promise<void> {
  await browser.waitUntil(
    async () => {
      for (const handle of await browser.getWindowHandles()) {
        await browser.switchToWindow(handle);
        const current = await browser.execute(
          () => document.documentElement.dataset.window,
        );
        if (current === label) {
          return true;
        }
      }
      return false;
    },
    { timeoutMsg: `no apareció la ventana «${label}»` },
  );
}

/** Empieza a guardar cada texto que muestra la píldora. */
export async function recordPill(): Promise<void> {
  await switchTo("pill");
  await browser.execute(() => {
    window.pillTexts = [];
    new MutationObserver(() => {
      const text = document.querySelector(".pill-text")?.textContent;
      if (text && text !== window.pillTexts.at(-1)) {
        window.pillTexts.push(text);
      }
    }).observe(document.body, {
      characterData: true,
      childList: true,
      subtree: true,
    });
  });
}

/** Textos que mostró la píldora desde que empezó el dictado. */
export async function dictationTexts(): Promise<string[]> {
  await switchTo("pill");
  const texts = await browser.execute(() => window.pillTexts);
  // Antes queda el aviso de la segunda copia: «dicta-me ya está abierto».
  const start = texts.indexOf("Escuchando");
  return start === -1 ? [] : texts.slice(start);
}

/**
 * Abre los ajustes con una segunda copia de la app, que se cierra sola (ADR 0023), y
 * espera a que el dictado esté listo. WebDriver no puede usar la bandeja.
 */
export async function openSettings(mode: DictationMode): Promise<void> {
  spawn(APP, { stdio: "ignore" });
  await switchTo("settings");
  // Guardar el modo que ya está no cambia nada, pero espera a que termine el arranque:
  // el modelo cargado y el atajo registrado.
  await browser.execute(
    (mode) => window.__TAURI_INTERNALS__.invoke("set_mode", { mode }),
    mode,
  );
}

/** Abre una pestaña de los ajustes. */
export async function openTab(name: string): Promise<void> {
  await switchTo("settings");
  await browser.$(`button[role="tab"]=${name}`).click();
}

/** Pone el cursor en «Reemplazar por», donde se pega el texto. No se guarda. */
export async function focusField(): Promise<void> {
  await openTab("Diccionario");
  await browser.$(FIELD).click();
}

/** Texto de «Reemplazar por». */
export async function fieldText(): Promise<string> {
  await switchTo("settings");
  return browser.$(FIELD).getValue();
}

/** Mantiene el atajo con teclas reales. Falla si otra app está al frente. */
export function pressHotkey(holdMs: number): void {
  powershell([
    "-File",
    path.join(import.meta.dirname, "keys.ps1"),
    "-App",
    APP,
    "-HoldMs",
    String(holdMs),
  ]);
}

/** Espera a que el dictado llegue al historial y devuelve su texto. */
export async function waitForDictation(): Promise<string> {
  await browser.waitUntil(() => fs.existsSync(HISTORY), {
    timeout: 30_000,
    timeoutMsg: "el dictado no llegó al historial",
  });
  const { entries } = JSON.parse(fs.readFileSync(HISTORY, "utf8")) as {
    entries: HistoryPayload[];
  };
  return entries[0]?.text ?? "";
}

/** Texto del portapapeles, o vacío si tiene otra cosa. */
export function readClipboard(): string {
  return powershell([
    "-Command",
    "[Console]::OutputEncoding = [Text.Encoding]::UTF8; [Console]::Out.Write((Get-Clipboard -Raw))",
  ]);
}

/** Copia `text`, o vacía el portapapeles. */
export function writeClipboard(text: string): void {
  powershell(
    [
      "-Command",
      "[Console]::InputEncoding = [Text.Encoding]::UTF8; $text = [Console]::In.ReadToEnd(); " +
        "if ($text) { Set-Clipboard -Value $text } else { Set-Clipboard -Value $null }",
    ],
    text,
  );
}

/** Corre Windows PowerShell y devuelve lo que imprime. Si falla, lanza su error. */
export function powershell(args: string[], input = ""): string {
  try {
    return execFileSync(
      "powershell.exe",
      ["-NoProfile", "-ExecutionPolicy", "Bypass", ...args],
      { encoding: "utf8", input, stdio: "pipe" },
    );
  } catch (error) {
    const { stderr } = error as { stderr?: string };
    throw new Error(stderr?.trim() || String(error), { cause: error });
  }
}
