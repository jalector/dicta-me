// Dictado completo en modo alternar, con el micrófono cambiado por un WAV (ADR 0026).
import { browser, expect } from "@wdio/globals";
import {
  dictationTexts,
  fieldText,
  focusField,
  openSettings,
  PHRASE,
  pressHotkey,
  readClipboard,
  recordPill,
  waitForDictation,
  writeClipboard,
} from "./app";

/** Una pulsación corta: al volver, las teclas ya están sueltas. */
const TAP_MS = 100;

describe("dictado en modo alternar", () => {
  let previousClipboard = "";

  before(async () => {
    previousClipboard = readClipboard();
    await recordPill();
    await openSettings("toggle");
    await focusField();
  });

  after(() => {
    writeClipboard(previousClipboard);
  });

  it("rf10_toggle_hotkey_starts_and_stops", async () => {
    pressHotkey(TAP_MS);
    // En modo mantener, soltar las teclas ya habría terminado la grabación.
    await browser.pause(1_000);
    expect(await dictationTexts()).toEqual(["Escuchando"]);
    expect(await fieldText()).toBe("");

    pressHotkey(TAP_MS);
    await waitForDictation();
    await browser.waitUntil(
      async () => (await dictationTexts()).includes("Listo"),
      { timeoutMsg: "la píldora no mostró «Listo»" },
    );

    expect(await dictationTexts()).toEqual([
      "Escuchando",
      "Transcribiendo",
      "Listo",
    ]);
    expect((await fieldText()).toLowerCase()).toContain(PHRASE);
  });
});
