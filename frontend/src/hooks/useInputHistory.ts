import { useCallback, useRef, useState } from "react";

export const DEFAULT_MAX_INPUT_HISTORY = 20;
export const LARGE_INPUT_CHANGE_THRESHOLD = 40;

export interface UseInputHistoryOptions {
  maxEntries?: number;
}

export interface UseInputHistoryResult {
  canUndo: boolean;
  historyCount: number;
  pushSnapshot: (text: string) => void;
  popSnapshot: () => string | null;
}

/**
 * 纯内存轻量输入撤销栈（固定容量，绝不写入 localStorage 或 rules.yaml）。
 * 用于在「清空输入」「复制并清空」或大段变更前记录可恢复快照，
 * 不劫持原生 textarea 的 Ctrl/Cmd+Z 逐字撤销。
 */
export function useInputHistory({
  maxEntries = DEFAULT_MAX_INPUT_HISTORY,
}: UseInputHistoryOptions = {}): UseInputHistoryResult {
  const stackRef = useRef<string[]>([]);
  const [historyCount, setHistoryCount] = useState(0);

  const pushSnapshot = useCallback(
    (text: string) => {
      const stack = stackRef.current;
      if (stack.length > 0 && stack[stack.length - 1] === text) {
        return;
      }
      const next = [...stack, text];
      const trimmed = next.length > maxEntries ? next.slice(next.length - maxEntries) : next;
      stackRef.current = trimmed;
      setHistoryCount(trimmed.length);
    },
    [maxEntries],
  );

  const popSnapshot = useCallback((): string | null => {
    const stack = stackRef.current;
    if (stack.length === 0) return null;
    const previous = stack[stack.length - 1];
    stackRef.current = stack.slice(0, -1);
    setHistoryCount(stackRef.current.length);
    return previous;
  }, []);

  return {
    canUndo: historyCount > 0,
    historyCount,
    pushSnapshot,
    popSnapshot,
  };
}
