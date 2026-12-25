import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { DEFAULT_MAX_INPUT_HISTORY, useInputHistory } from "@/hooks/useInputHistory";

describe("useInputHistory", () => {
  it("pushes, deduplicates, pops in LIFO order, and never writes to localStorage", () => {
    const setItemSpy = vi.spyOn(Storage.prototype, "setItem");
    const { result } = renderHook(() => useInputHistory());

    expect(result.current.canUndo).toBe(false);
    expect(result.current.historyCount).toBe(0);

    act(() => {
      result.current.pushSnapshot("第一段文案");
      result.current.pushSnapshot("第一段文案"); // 连续相同快照去重
      result.current.pushSnapshot("第二段文案");
    });

    expect(result.current.canUndo).toBe(true);
    expect(result.current.historyCount).toBe(2);

    let popped: string | null = null;
    act(() => {
      popped = result.current.popSnapshot();
    });
    expect(popped).toBe("第二段文案");
    expect(result.current.historyCount).toBe(1);

    act(() => {
      popped = result.current.popSnapshot();
    });
    expect(popped).toBe("第一段文案");
    expect(result.current.canUndo).toBe(false);

    act(() => {
      popped = result.current.popSnapshot();
    });
    expect(popped).toBeNull();
    expect(setItemSpy).not.toHaveBeenCalled();
    setItemSpy.mockRestore();
  });

  it("enforces fixed capacity by dropping oldest entries", () => {
    const { result } = renderHook(() => useInputHistory({ maxEntries: DEFAULT_MAX_INPUT_HISTORY }));

    act(() => {
      for (let i = 0; i < DEFAULT_MAX_INPUT_HISTORY + 5; i += 1) {
        result.current.pushSnapshot(`entry-${i}`);
      }
    });

    expect(result.current.historyCount).toBe(DEFAULT_MAX_INPUT_HISTORY);
    let last: string | null = null;
    act(() => {
      for (let i = 0; i < DEFAULT_MAX_INPUT_HISTORY; i += 1) {
        last = result.current.popSnapshot();
      }
    });
    // 最旧的 entry-0..entry-4 已被淘汰，保留的起点应为 entry-5
    expect(last).toBe("entry-5");
    expect(result.current.canUndo).toBe(false);
  });
});
