import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HISTORY_ADDED, type HistoryPayload } from "../../ipc/events";
import { COPIED_MS } from "../../viewmodels/useHistory";
import { HistoryTab } from "./HistoryTab";

const OLDER: HistoryPayload = {
  text: "Hola, mundo.",
  createdAt: new Date(2026, 11, 22, 9, 30).getTime(),
};
const NEWER: HistoryPayload = {
  text: "Primera línea.\nSegunda línea.",
  createdAt: new Date(2026, 11, 23, 14, 5).getTime(),
};

/** Lo que devuelve `recent_history`, o `null` si falla. */
let history: HistoryPayload[] | null;
let copied: string[];
let copyFails: boolean;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  history = [NEWER, OLDER];
  copied = [];
  copyFails = false;
  mockIPC(
    (cmd, payload) => {
      if (cmd === "recent_history") {
        if (history === null) {
          throw new Error("disco");
        }
        return history;
      }
      if (cmd === "copy_text") {
        if (copyFails) {
          throw new Error("portapapeles");
        }
        copied.push((payload as { text: string }).text);
      }
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  vi.useRealTimers();
});

async function renderTab() {
  render(<HistoryTab />);
  await act(async () => {});
}

function item(index: number): HTMLElement {
  return screen.getAllByRole("listitem")[index];
}

async function clickCopy(index: number) {
  await act(async () => {
    fireEvent.click(within(item(index)).getByRole("button"));
    await Promise.resolve();
  });
}

describe("HistoryTab", () => {
  it("rf09_shows_full_texts_with_date_newest_first", async () => {
    await renderTab();

    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(item(0)).toHaveTextContent(/23 dic 2026.*2:05/);
    // El texto completo, con su salto de línea.
    expect(item(0).querySelector(".history-text")?.textContent).toBe(
      NEWER.text,
    );
    expect(item(1)).toHaveTextContent(/22 dic 2026.*9:30/);
    expect(item(1)).toHaveTextContent("Hola, mundo.");
  });

  it("rf09_reloads_when_a_dictation_is_added", async () => {
    history = [OLDER];
    await renderTab();
    expect(screen.getAllByRole("listitem")).toHaveLength(1);

    history = [NEWER, OLDER];
    await act(() => emit(HISTORY_ADDED, NEWER));

    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(item(0)).toHaveTextContent("Segunda línea.");
  });

  it("rf09_copies_the_whole_text_and_confirms", async () => {
    await renderTab();

    await clickCopy(0);

    expect(copied).toEqual([NEWER.text]);
    expect(within(item(0)).getByRole("button")).toHaveTextContent("Copiado");
    expect(within(item(1)).getByRole("button")).toHaveTextContent("Copiar");

    act(() => {
      vi.advanceTimersByTime(COPIED_MS - 1);
    });
    expect(within(item(0)).getByRole("button")).toHaveTextContent("Copiado");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(within(item(0)).getByRole("button").textContent).toBe("Copiar");
  });

  it("rf09_shows_copy_error_next_to_the_entry", async () => {
    copyFails = true;
    await renderTab();

    await clickCopy(1);

    expect(within(item(1)).getByRole("alert")).toHaveTextContent(
      "No se pudo copiar",
    );
    expect(within(item(1)).getByRole("button").textContent).toBe("Copiar");
    expect(within(item(0)).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("rf09_shows_empty_history_message", async () => {
    history = [];
    await renderTab();

    expect(screen.getByText("Todavía no hay dictados")).toBeInTheDocument();
    expect(screen.queryByRole("listitem")).not.toBeInTheDocument();
  });

  it("rf09_does_not_call_an_unreadable_history_empty", async () => {
    history = null;
    await renderTab();

    expect(screen.getByRole("alert")).toHaveTextContent(
      "No se pudo leer el historial",
    );
    expect(
      screen.queryByText("Todavía no hay dictados"),
    ).not.toBeInTheDocument();
  });
});
