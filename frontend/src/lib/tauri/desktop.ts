import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauri } from "./core";
import {
  ensureCharacterConversion,
  ensureReplacements,
  type ClipboardFormatOutcome,
  type DesktopRuntimeStatus,
  type TraySyncedSettings,
} from "./types";

/** 读取桌面端托盘与全局热键运行态；浏览器演示模式返回静态默认态。 */
export async function getDesktopRuntimeStatus(): Promise<DesktopRuntimeStatus> {
  if (!isTauri()) {
    return {
      trayActive: false,
      trayError: null,
      hotkeyStatus: "disabled",
      hotkeyBinding: null,
      hotkeyError: null,
    };
  }
  return invoke<DesktopRuntimeStatus>("get_desktop_runtime_status");
}

/** 显式触发一次后端剪贴板排版；浏览器演示模式返回安全提示。 */
export async function formatClipboardNow(): Promise<ClipboardFormatOutcome> {
  if (!isTauri()) {
    return {
      status: "error",
      totalChanges: 0,
      message: "浏览器演示模式不支持剪贴板全局排版。",
      errorCode: "internal",
    };
  }
  return invoke<ClipboardFormatOutcome>("format_clipboard_now");
}

/** 监听后端剪贴板排版结果事件（载荷不含正文）；浏览器演示模式返回空清理函数。 */
export async function onClipboardFormatResult(
  handler: (outcome: ClipboardFormatOutcome) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<ClipboardFormatOutcome>("clipboard-format-result", (event) => {
    handler(event.payload);
  });
}

/** 监听托盘切换预设事件（载荷仅含配置快照）；浏览器演示模式返回空清理函数。 */
export async function onSettingsSyncedFromTray(
  handler: (snapshot: TraySyncedSettings) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<TraySyncedSettings>("settings-synced-from-tray", (event) => {
    const payload = event.payload;
    handler({
      enabled: Array.isArray(payload?.enabled)
        ? payload.enabled.filter((key): key is string => typeof key === "string")
        : [],
      replacements: ensureReplacements(payload?.replacements),
      conversion: ensureCharacterConversion(payload?.conversion),
    });
  });
}
