import { useCallback, useState } from "react";

const LS_DIFF_HIGHLIGHT_KEY = "ccw-formatter-diff-highlight";

function readPreference(): boolean {
  try {
    return window.localStorage.getItem(LS_DIFF_HIGHLIGHT_KEY) === "true";
  } catch {
    return false;
  }
}

function writePreference(value: boolean): void {
  try {
    window.localStorage.setItem(LS_DIFF_HIGHLIGHT_KEY, value ? "true" : "false");
  } catch {
    // localStorage 不可用时静默忽略。
  }
}

export interface UseDiffHighlightPreferenceResult {
  enabled: boolean;
  setEnabled: (next: boolean) => void;
  toggle: () => boolean;
}

/**
 * 结果区「高亮差异」开关偏好，仅保存在前端 localStorage，不写入 rules.yaml。
 */
export function useDiffHighlightPreference(): UseDiffHighlightPreferenceResult {
  const [enabled, setEnabledState] = useState<boolean>(readPreference);

  const setEnabled = useCallback((next: boolean) => {
    setEnabledState(next);
    writePreference(next);
  }, []);

  const toggle = useCallback(() => {
    let nextValue = false;
    setEnabledState((prev) => {
      nextValue = !prev;
      writePreference(nextValue);
      return nextValue;
    });
    return nextValue;
  }, []);

  return { enabled, setEnabled, toggle };
}
