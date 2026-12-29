import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SettingsPayload } from "../../ipc/commands";
import {
  APP_NOTICE,
  SETTINGS_CHANGED,
  type NoticeName,
} from "../../ipc/events";
import { WAITING_MS } from "../../viewmodels/useSettings";
import { SettingsWindow } from "./SettingsWindow";

/** Ajustes en el disco. */
let saved: SettingsPayload;
/** Lo que responde `startup_notice`: `null` si hay dictado. */
let notice: NoticeName | null;
/** Llamadas a los comandos `set_*`, en orden. */
let changes: [string, unknown][];
/** Error con el que falla el siguiente cambio. */
let failure: string | null;
/** Si tiene valor, los cambios esperan a que se llame, como durante un dictado. */
let release: (() => void) | null;
let holdChanges: boolean;
/** Lo que dice Windows del inicio con la sesión. */
let autostart: boolean;
/** Cambios pedidos con `set_autostart`, en orden. */
let autostartChanges: unknown[];
/** Windows no permite cambiar el inicio. */
let autostartBlocked: boolean;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  saved = {
    hotkey: "Ctrl+Alt+Space",
    mode: "hold",
    microphone: null,
    model: "fast",
    dictionary: [],
  };
  notice = null;
  changes = [];
  failure = null;
  release = null;
  holdChanges = false;
  autostart = false;
  autostartChanges = [];
  autostartBlocked = false;
  mockIPC(
    async (cmd, payload) => {
      if (cmd === "get_settings") {
        return saved;
      }
      if (cmd === "startup_notice") {
        return notice;
      }
      if (cmd === "list_microphones") {
        return [];
      }
      if (cmd === "get_autostart") {
        return autostart;
      }
      if (cmd === "set_autostart") {
        autostartChanges.push(payload);
        if (autostartBlocked) {
          // El comando rechaza sin detalle: el motivo solo sale en stderr.
          // eslint-disable-next-line @typescript-eslint/only-throw-error
          throw null;
        }
        autostart = (payload as { enabled: boolean }).enabled;
        return autostart;
      }
      if (cmd.startsWith("set_")) {
        changes.push([cmd, payload]);
        if (holdChanges) {
          await new Promise<void>((resolve) => {
            release = resolve;
          });
        }
        if (failure !== null) {
          // Los comandos de Tauri rechazan con el valor serializado, no con un Error.
          // eslint-disable-next-line @typescript-eslint/only-throw-error
          throw failure;
        }
        saved = { ...saved, ...(payload as Partial<SettingsPayload>) };
        return saved;
      }
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  vi.useRealTimers();
});

async function renderGeneral() {
  render(<SettingsWindow />);
  await act(async () => {});
}

/** Deja responder a los comandos pendientes. */
async function settle(action: () => void) {
  await act(async () => {
    action();
    await Promise.resolve();
  });
  await act(async () => {});
}

function button(name: string) {
  return screen.getByRole("button", { name });
}

function hotkeyText() {
  return document.querySelector(".settings-hotkey")?.textContent;
}

function autostartBox() {
  return screen.getByLabelText("Abrir dicta-me al iniciar Windows");
}

function startCapture() {
  button("Cambiar").focus();
  fireEvent.click(button("Cambiar"));
}

/** Captura una tecla sola, como F9, y deja aplicar el cambio. */
async function captureKey(code: string) {
  startCapture();
  fireEvent.keyDown(button("Cancelar"), { code });
  await settle(() => {
    fireEvent.keyUp(button("Cancelar"), { code });
  });
}

const CTRL_SHIFT = { ctrlKey: true, shiftKey: true };

describe("GeneralTab", () => {
  it("rf07_shows_hotkey_in_spanish", async () => {
    await renderGeneral();

    expect(hotkeyText()).toBe("Ctrl+Alt+Espacio");
  });

  it("rf07_captures_hotkey_on_key_release", async () => {
    await renderGeneral();
    startCapture();
    expect(
      screen.getByText("Pulsa el nuevo atajo. Esc para cancelar"),
    ).toBeInTheDocument();

    fireEvent.keyDown(button("Cancelar"), {
      code: "ControlLeft",
      ctrlKey: true,
    });
    expect(hotkeyText()).toBe("Ctrl+…");
    fireEvent.keyDown(button("Cancelar"), { code: "ShiftLeft", ...CTRL_SHIFT });
    fireEvent.keyDown(button("Cancelar"), { code: "KeyD", ...CTRL_SHIFT });
    expect(hotkeyText()).toBe("Ctrl+Shift+D");
    // Mientras la tecla sigue presionada no se envía nada, aunque se suelte Shift.
    fireEvent.keyUp(button("Cancelar"), { code: "ShiftLeft", ctrlKey: true });
    expect(changes).toEqual([]);

    await settle(() => {
      fireEvent.keyUp(button("Cancelar"), { code: "KeyD", ctrlKey: true });
    });

    expect(changes).toEqual([["set_hotkey", { hotkey: "Ctrl+Shift+D" }]]);
    expect(hotkeyText()).toBe("Ctrl+Shift+D");
    expect(button("Cambiar")).toHaveFocus();
  });

  it("rf07_capture_ignores_symbol_keys", async () => {
    await renderGeneral();
    startCapture();

    // La Ñ de un teclado en español.
    const enye = { code: "Semicolon", ctrlKey: true };
    fireEvent.keyDown(button("Cancelar"), enye);
    fireEvent.keyUp(button("Cancelar"), enye);

    expect(hotkeyText()).toBe("Ctrl+…");
    expect(changes).toEqual([]);
  });

  it("rf07_escape_and_blur_cancel_capture", async () => {
    await renderGeneral();

    startCapture();
    fireEvent.keyDown(button("Cancelar"), { code: "Escape" });
    expect(hotkeyText()).toBe("Ctrl+Alt+Espacio");

    startCapture();
    fireEvent.keyDown(button("Cancelar"), { code: "KeyD", ctrlKey: true });
    fireEvent.blur(button("Cancelar"));
    expect(hotkeyText()).toBe("Ctrl+Alt+Espacio");

    startCapture();
    fireEvent.click(button("Cancelar"));
    expect(hotkeyText()).toBe("Ctrl+Alt+Espacio");

    expect(changes).toEqual([]);
  });

  it("rf07_shows_error_and_keeps_previous_hotkey", async () => {
    await renderGeneral();
    const rows = [
      [
        "hotkeyInvalid",
        "Usa Ctrl, Alt o Win con otra tecla, o una tecla F1 a F24",
      ],
      ["hotkeyTaken", "Otra app ya usa ese atajo. Elige otro"],
      ["storage", "No se pudieron guardar los ajustes"],
    ] as const;

    for (const [error, message] of rows) {
      failure = error;
      await captureKey("KeyD");

      expect(screen.getByRole("alert")).toHaveTextContent(message);
      expect(hotkeyText()).toBe("Ctrl+Alt+Espacio");
    }

    // Un cambio que sí funciona quita el error.
    failure = null;
    await captureKey("F9");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(hotkeyText()).toBe("F9");
  });

  it("rf07_general_tab_explains_busy_hotkey", async () => {
    const message = "Otra app usa este atajo. Elige otro para poder dictar";
    notice = "hotkeyUnavailable";
    await renderGeneral();
    expect(screen.getByRole("alert")).toHaveTextContent(message);

    // Cambiar otro ajuste no libera el atajo.
    await settle(() => {
      fireEvent.click(screen.getByLabelText("Pulsar para empezar y terminar"));
    });
    expect(screen.getByRole("alert")).toHaveTextContent(message);

    // El error de un intento ocupa su lugar: nunca hay dos mensajes.
    failure = "hotkeyTaken";
    await captureKey("F8");
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Otra app ya usa ese atajo. Elige otro",
    );

    // Con un atajo libre el dictado arranca, y el motivo se va.
    failure = null;
    notice = null;
    await captureKey("F9");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("rf07_general_tab_only_explains_the_hotkey", async () => {
    notice = "startFailed";
    await renderGeneral();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    // La ventana ya estaba abierta cuando falló el atajo.
    notice = "hotkeyUnavailable";
    await act(async () => {
      await emit(APP_NOTICE, { notice });
    });
    expect(screen.getByRole("alert")).toBeInTheDocument();
  });

  it("rf07_shows_saved_value_when_dictation_does_not_start", async () => {
    await renderGeneral();
    failure = "startFailed";
    // El comando guardó el cambio antes de fallar.
    saved = { ...saved, mode: "toggle" };

    await settle(() => {
      fireEvent.click(screen.getByLabelText("Pulsar para empezar y terminar"));
    });

    expect(screen.getByRole("alert")).toHaveTextContent(
      "El cambio se guardó, pero el dictado no pudo iniciar",
    );
    expect(
      screen.getByLabelText("Pulsar para empezar y terminar"),
    ).toBeChecked();
  });

  it("rf10_changes_dictation_mode", async () => {
    await renderGeneral();
    const hold = screen.getByLabelText("Mantener para hablar");
    const toggle = screen.getByLabelText("Pulsar para empezar y terminar");
    expect(hold).toBeChecked();

    await settle(() => {
      fireEvent.click(toggle);
    });
    expect(toggle).toBeChecked();

    await settle(() => {
      fireEvent.click(hold);
    });
    expect(hold).toBeChecked();
    expect(changes).toEqual([
      ["set_mode", { mode: "toggle" }],
      ["set_mode", { mode: "hold" }],
    ]);
  });

  it("rf07_disables_controls_while_applying", async () => {
    await renderGeneral();
    holdChanges = true;
    const toggle = screen.getByLabelText("Pulsar para empezar y terminar");

    await settle(() => {
      fireEvent.click(toggle);
    });

    // El valor elegido ya se ve, pero nada se puede cambiar.
    expect(toggle).toBeChecked();
    expect(toggle).toBeDisabled();
    expect(button("Cambiar")).toBeDisabled();

    await settle(() => release?.());

    expect(toggle).toBeEnabled();
    expect(button("Cambiar")).toBeEnabled();
  });

  it("rf07_explains_the_wait_after_half_a_second", async () => {
    await renderGeneral();
    holdChanges = true;
    await settle(() => {
      fireEvent.click(screen.getByLabelText("Pulsar para empezar y terminar"));
    });

    act(() => {
      vi.advanceTimersByTime(WAITING_MS - 1);
    });
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.getByRole("status")).toHaveTextContent(
      "Se aplicará al terminar el dictado en curso",
    );

    await settle(() => release?.());
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("rf07_reloads_settings_when_they_change_elsewhere", async () => {
    await renderGeneral();
    expect(hotkeyText()).toBe("Ctrl+Alt+Espacio");

    // Otra ventana, o la descarga de un modelo, guardó un cambio.
    saved = { ...saved, hotkey: "F9" };
    await settle(() => {
      void emit(SETTINGS_CHANGED);
    });

    expect(hotkeyText()).toBe("F9");
    expect(changes).toEqual([]);
  });

  it("rf07_a_reload_does_not_undo_a_change_in_progress", async () => {
    await renderGeneral();
    holdChanges = true;
    const toggle = screen.getByLabelText("Pulsar para empezar y terminar");
    await settle(() => {
      fireEvent.click(toggle);
    });

    // En el disco todavía está el modo anterior.
    saved = { ...saved, hotkey: "F9" };
    await settle(() => {
      void emit(SETTINGS_CHANGED);
    });
    expect(toggle).toBeChecked();

    await settle(() => release?.());
    expect(toggle).toBeChecked();
    expect(hotkeyText()).toBe("F9");
  });

  it("rf07_shows_the_autostart_value_from_windows", async () => {
    await renderGeneral();
    expect(screen.getByRole("group", { name: "Inicio" })).toBeInTheDocument();
    expect(autostartBox()).not.toBeChecked();
    expect(autostartBox()).toBeEnabled();
    cleanup();

    autostart = true;
    await renderGeneral();
    expect(autostartBox()).toBeChecked();
    expect(autostartChanges).toEqual([]);
  });

  it("rf07_changes_autostart", async () => {
    await renderGeneral();

    await settle(() => {
      fireEvent.click(autostartBox());
    });
    expect(autostartBox()).toBeChecked();

    await settle(() => {
      fireEvent.click(autostartBox());
    });
    expect(autostartBox()).not.toBeChecked();
    expect(autostartChanges).toEqual([{ enabled: true }, { enabled: false }]);
    // No es un ajuste de `settings.json`: no guarda nada ni reinicia el dictado.
    expect(changes).toEqual([]);
  });

  it("rf07_explains_an_autostart_error", async () => {
    await renderGeneral();
    autostartBlocked = true;

    await settle(() => {
      fireEvent.click(autostartBox());
    });
    expect(screen.getByRole("alert")).toHaveTextContent(
      "No se pudo cambiar el inicio con Windows",
    );
    expect(autostartBox()).not.toBeChecked();
    expect(autostartBox()).toBeEnabled();

    // Un cambio que sí funciona quita el error.
    autostartBlocked = false;
    await settle(() => {
      fireEvent.click(autostartBox());
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(autostartBox()).toBeChecked();
  });

  it("rf07_reads_autostart_again_on_focus", async () => {
    autostart = true;
    await renderGeneral();
    expect(autostartBox()).toBeChecked();

    // La persona lo apagó en el Administrador de tareas.
    autostart = false;
    expect(autostartBox()).toBeChecked();
    await settle(() => {
      fireEvent.focus(window);
    });

    expect(autostartBox()).not.toBeChecked();
    expect(autostartChanges).toEqual([]);
  });

  it("rf07_tabs_work_with_the_keyboard", async () => {
    await renderGeneral();
    const general = screen.getByRole("tab", { name: "General" });
    const audio = screen.getByRole("tab", { name: "Audio" });
    const history = screen.getByRole("tab", { name: "Historial" });
    expect(general).toHaveAttribute("aria-selected", "true");

    general.focus();
    fireEvent.keyDown(general, { key: "ArrowRight" });
    expect(audio).toHaveFocus();
    expect(audio).toHaveAttribute("aria-selected", "true");

    fireEvent.keyDown(audio, { key: "End" });
    expect(history).toHaveFocus();
    // Da la vuelta al llegar al final.
    fireEvent.keyDown(history, { key: "ArrowRight" });
    expect(general).toHaveFocus();
    await act(async () => {});
  });
});
