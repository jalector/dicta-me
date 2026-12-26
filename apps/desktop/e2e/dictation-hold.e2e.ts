// Dictado completo en modo mantener, con el micrófono cambiado por un WAV (ADR 0026).
import { $, browser, expect } from "@wdio/globals";
import {
  dictationTexts,
  fieldText,
  focusField,
  openSettings,
  openTab,
  PHRASE,
  pressHotkey,
  readClipboard,
  recordPill,
  waitForDictation,
  writeClipboard,
} from "./app";

const COPIED = "Texto que la persona había copiado: ¿sigue aquí?";

describe("dictado en modo mantener", () => {
  let previousClipboard = "";
  let dictated = "";

  before(async () => {
    previousClipboard = readClipboard();
    writeClipboard(COPIED);
    await recordPill();
    await openSettings("hold");
    await focusField();
    pressHotkey(1_000);
    dictated = await waitForDictation();
  });

  after(() => {
    writeClipboard(previousClipboard);
  });

  it("rf01_hold_hotkey_dictates_into_the_focused_field", async () => {
    await browser.waitUntil(async () => (await fieldText()) !== "", {
      timeoutMsg: "no se pegó nada en el campo",
    });

    expect((await fieldText()).toLowerCase()).toContain(PHRASE);
  });

  it("rf05_pill_shows_every_state", async () => {
    await browser.waitUntil(
      async () => (await dictationTexts()).includes("Listo"),
      { timeoutMsg: "la píldora no mostró «Listo»" },
    );

    expect(await dictationTexts()).toEqual([
      "Escuchando",
      "Transcribiendo",
      "Listo",
    ]);
  });

  it("rf04_restores_clipboard_after_paste", () => {
    // «Listo» aparece después de restaurar el portapapeles.
    expect(readClipboard()).toBe(COPIED);
  });

  it("rf09_dictation_appears_in_history", async () => {
    await openTab("Historial");

    await expect($(".history-text")).toHaveText(dictated);
    expect(dictated.toLowerCase()).toContain(PHRASE);
  });
});
