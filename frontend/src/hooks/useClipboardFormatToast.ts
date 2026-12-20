import { useEffect, useState } from "react";
import {
  onClipboardFormatResult,
  type ClipboardFormatOutcome,
} from "@/lib/tauri";

const TOAST_DURATION_MS = 3000;

/** 监听后端单次剪贴板排版结果事件（不含正文），展示 3 秒自动消失的轻量状态条。 */
export function useClipboardFormatToast(): ClipboardFormatOutcome | null {
  const [toast, setToast] = useState<ClipboardFormatOutcome | null>(null);

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    let unlisten: (() => void) | undefined;

    void onClipboardFormatResult((outcome) => {
      if (!active) return;
      setToast(outcome);
      if (timer !== undefined) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        if (active) setToast(null);
      }, TOAST_DURATION_MS);
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });

    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
      unlisten?.();
    };
  }, []);

  return toast;
}
