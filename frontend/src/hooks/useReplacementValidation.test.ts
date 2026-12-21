import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

import { useReplacementValidation } from "@/hooks/useReplacementValidation";
import type { ReplacementPair } from "@/lib/tauri";

describe("useReplacementValidation", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {},
      configurable: true,
      writable: true,
    });
  });

  it("debounces validate_replacements and skips call when no regex rows exist", async () => {
    const { result, rerender } = renderHook(
      ({ items }: { items: ReplacementPair[] }) => useReplacementValidation(items, 100),
      {
        initialProps: {
          items: [{ from: "foo", to: "bar", active: true }] as ReplacementPair[],
        },
      },
    );

    await act(async () => {
      vi.advanceTimersByTime(200);
    });
    expect(invokeMock).not.toHaveBeenCalled();
    expect(result.current.size).toBe(0);

    invokeMock.mockResolvedValueOnce([
      { index: 0, code: "invalid_regex", message: "正则语法错误" },
    ]);
    rerender({
      items: [{ from: "(", to: "", active: true, is_regex: true }],
    });

    await act(async () => {
      vi.advanceTimersByTime(100);
      await Promise.resolve();
    });

    expect(invokeMock).toHaveBeenCalledWith("validate_replacements", {
      replacements: [{ from: "(", to: "", active: true, is_regex: true }],
    });
    expect(result.current.get(0)?.message).toBe("正则语法错误");
    vi.useRealTimers();
  });
});
