import { mockIPC } from "@tauri-apps/api/mocks";
import { renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useCoreVersion } from "./useCoreVersion";

describe("useCoreVersion", () => {
  it("rnf06_returns_core_version_when_command_succeeds", async () => {
    mockIPC((cmd) => (cmd === "core_version" ? "0.1.0" : undefined));

    const { result } = renderHook(() => useCoreVersion());

    expect(result.current).toEqual({ status: "loading" });
    await waitFor(() => {
      expect(result.current).toEqual({ status: "ready", version: "0.1.0" });
    });
  });

  it("rnf06_returns_error_when_command_fails", async () => {
    mockIPC(() => {
      throw new Error("comando no disponible");
    });

    const { result } = renderHook(() => useCoreVersion());

    await waitFor(() => {
      expect(result.current).toEqual({
        status: "error",
        message: "comando no disponible",
      });
    });
  });
});
