import { useCallback, useRef, useState } from "react";

import type { CharacterConversion, OutputMode, ReplacementPair, UserSettings } from "@/lib/tauri";
import { LARGE_INPUT_CHANGE_THRESHOLD, useInputHistory } from "./useInputHistory";

export interface UseInputFormattingOptions {
  enabled: string[];
  replacements?: ReplacementPair[];
  conversion?: CharacterConversion;
  outputMode?: OutputMode;
  scheduleFormat: (input: string, enabled: string[], delayOverride?: number, options?: {
    replacements?: ReplacementPair[];
    conversion?: CharacterConversion;
  }) => void;
  schedulePersist: (patch?: Partial<UserSettings>) => void;
}

export interface UseInputFormattingResult {
  input: string;
  setInput: (input: string) => void;
  onInputChange: (input: string) => void;
  canUndo: boolean;
  historyCount: number;
  recordClearSnapshot: () => void;
  onUndoInput: () => boolean;
}

/** 管理输入值、纯内存撤销栈，以及输入变化触发的格式化和设置防抖保存。 */
export function useInputFormatting({
  enabled,
  replacements,
  conversion,
  outputMode = "realtime",
  scheduleFormat,
  schedulePersist,
}: UseInputFormattingOptions): UseInputFormattingResult {
  const [input, setInputState] = useState("");
  const inputRef = useRef("");
  const history = useInputHistory();

  const setInput = useCallback((nextInput: string) => {
    inputRef.current = nextInput;
    setInputState(nextInput);
  }, []);

  const recordClearSnapshot = useCallback(() => {
    if (inputRef.current.length > 0) {
      history.pushSnapshot(inputRef.current);
    }
  }, [history.pushSnapshot]);

  const onInputChange = useCallback(
    (nextInput: string) => {
      const prevInput = inputRef.current;
      if (
        prevInput !== nextInput &&
        (Math.abs(nextInput.length - prevInput.length) >= LARGE_INPUT_CHANGE_THRESHOLD ||
          (prevInput.length >= 20 && nextInput.length === 0))
      ) {
        history.pushSnapshot(prevInput);
      }
      inputRef.current = nextInput;
      setInputState(nextInput);
      if (outputMode === "realtime") {
        scheduleFormat(nextInput, enabled, undefined, { replacements: replacements ?? [], conversion: conversion ?? "none" });
      }
      schedulePersist({ enabled, last_input: nextInput, replacements: replacements ?? [], conversion: conversion ?? "none" });
    },
    [conversion, enabled, history.pushSnapshot, outputMode, replacements, scheduleFormat, schedulePersist],
  );

  const onUndoInput = useCallback(() => {
    const previous = history.popSnapshot();
    if (previous === null) return false;
    inputRef.current = previous;
    setInputState(previous);
    if (outputMode === "realtime") {
      scheduleFormat(previous, enabled, 0, {
        replacements: replacements ?? [],
        conversion: conversion ?? "none",
      });
    }
    schedulePersist({
      enabled,
      last_input: previous,
      replacements: replacements ?? [],
      conversion: conversion ?? "none",
    });
    return true;
  }, [conversion, enabled, history.popSnapshot, outputMode, replacements, scheduleFormat, schedulePersist]);

  return {
    input,
    setInput,
    onInputChange,
    canUndo: history.canUndo,
    historyCount: history.historyCount,
    recordClearSnapshot,
    onUndoInput,
  };
}