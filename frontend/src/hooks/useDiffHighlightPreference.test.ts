import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { useDiffHighlightPreference } from "./useDiffHighlightPreference";

describe("useDiffHighlightPreference", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("默认关闭，切换后持久化到 localStorage", () => {
    const { result } = renderHook(() => useDiffHighlightPreference());
    expect(result.current.enabled).toBe(false);

    act(() => {
      const next = result.current.toggle();
      expect(next).toBe(true);
    });
    expect(result.current.enabled).toBe(true);
    expect(window.localStorage.getItem("ccw-formatter-diff-highlight")).toBe("true");

    const { result: reloaded } = renderHook(() => useDiffHighlightPreference());
    expect(reloaded.current.enabled).toBe(true);
  });
});
