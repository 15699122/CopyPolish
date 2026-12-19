import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FormatOutcome } from "@/lib/tauri";
import { useFormatter } from "./useFormatter";

const mocks = vi.hoisted(() => ({
  formatTextDetailed: vi.fn(),
}));

vi.mock("@/lib/tauri", () => ({
  formatTextDetailed: mocks.formatTextDetailed,
  normalizeCommandError: (cause: unknown) => ({
    code: "internal",
    message: cause instanceof Error ? cause.message : "操作失败，请检查输入后重试。",
  }),
}));

const getSelection = (enabled: string[]) => ({ mode: "only" as const, keys: enabled });

function makeOutcome(text: string, overrides: Partial<FormatOutcome> = {}): FormatOutcome {
  return {
    text,
    ruleHits: [],
    requestHits: { replacements: 0, conversion: 0 },
    totalChanges: 0,
    diff: null,
    diffSkipped: null,
    ...overrides,
  };
}

describe("useFormatter", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("立即执行排版并传递当前规则选择与 outcome 状态", async () => {
    mocks.formatTextDetailed.mockResolvedValue(
      makeOutcome("formatted", {
        ruleHits: [{ key: "rule-a", count: 2 }],
        totalChanges: 2,
      }),
    );
    const { result } = renderHook(() => useFormatter({ getSelection, includeDiff: true }));

    act(() => {
      result.current.scheduleFormat("原文", ["rule-a"], 0);
    });

    await waitFor(() => expect(result.current.output).toBe("formatted"));
    expect(mocks.formatTextDetailed).toHaveBeenCalledWith(
      {
        text: "原文",
        selection: { mode: "only", keys: ["rule-a"] },
      },
      { includeDiff: true },
    );
    expect(result.current.outcome?.ruleHits).toEqual([{ key: "rule-a", count: 2 }]);
    expect(result.current.outcome?.totalChanges).toBe(2);
    expect(result.current.error).toBeNull();
    expect(result.current.isFormatting).toBe(false);
  });

  it("透传有序替换和简繁转换选项", async () => {
    mocks.formatTextDetailed.mockResolvedValue(makeOutcome("formatted"));
    const { result } = renderHook(() => useFormatter({ getSelection }));

    act(() => {
      result.current.scheduleFormat(
        "原文",
        ["rule-a"],
        0,
        { replacements: [{ from: "A", to: "甲", active: true }], conversion: "s2t" },
      );
    });

    await waitFor(() => expect(result.current.output).toBe("formatted"));
    expect(mocks.formatTextDetailed).toHaveBeenCalledWith(
      {
        text: "原文",
        selection: { mode: "only", keys: ["rule-a"] },
        replacements: [{ from: "A", to: "甲", active: true }],
        conversion: "s2t",
      },
      { includeDiff: false },
    );
  });

  it("旧请求完成后不会覆盖较新的请求结果", async () => {
    let resolveFirst!: (value: FormatOutcome) => void;
    let resolveSecond!: (value: FormatOutcome) => void;
    mocks.formatTextDetailed
      .mockImplementationOnce(() => new Promise<FormatOutcome>((resolve) => { resolveFirst = resolve; }))
      .mockImplementationOnce(() => new Promise<FormatOutcome>((resolve) => { resolveSecond = resolve; }));
    const { result } = renderHook(() => useFormatter({ getSelection }));

    act(() => {
      result.current.scheduleFormat("first", ["rule-a"], 0);
    });
    await waitFor(() => expect(mocks.formatTextDetailed).toHaveBeenCalledTimes(1));

    act(() => {
      result.current.scheduleFormat("second", ["rule-b"], 0);
    });
    await waitFor(() => expect(mocks.formatTextDetailed).toHaveBeenCalledTimes(2));
    resolveFirst(makeOutcome("first-result", { totalChanges: 1 }));
    resolveSecond(makeOutcome("second-result", { totalChanges: 3 }));

    await waitFor(() => expect(result.current.output).toBe("second-result"));
    expect(result.current.outcome?.totalChanges).toBe(3);
  });

  it("记录格式化错误并支持取消待执行任务", async () => {
    mocks.formatTextDetailed.mockRejectedValue(new Error("engine failed"));
    const { result } = renderHook(() => useFormatter({ getSelection }));

    act(() => {
      result.current.scheduleFormat("待取消", [], 1000);
      result.current.cancelFormat();
    });
    await new Promise((resolve) => window.setTimeout(resolve, 0));
    expect(mocks.formatTextDetailed).not.toHaveBeenCalled();

    act(() => {
      result.current.scheduleFormat("失败", [], 0);
    });
    await waitFor(() => expect(result.current.error).toContain("engine failed"));
    expect(result.current.isFormatting).toBe(false);
  });
});