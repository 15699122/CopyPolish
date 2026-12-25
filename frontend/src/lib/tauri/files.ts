import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauri } from "./core";
import {
  normalizeCommandError,
  SAFE_COMMAND_ERROR_MESSAGES,
  type CommandError,
  type CommandErrorCode,
  type ExportTextFileResult,
  type FileDragHoverPayload,
  type FileDropResultPayload,
  type ImportTextFileResult,
} from "./types";

/** 弹出原生打开对话框并安全导入 UTF-8 纯文本文件（最大 2 MiB）；演示模式拒绝。 */
export async function importTextFile(): Promise<ImportTextFileResult> {
  if (!isTauri()) {
    throw {
      code: "file_io_failed",
      message: "演示模式不支持本地文件导入（需桌面版）。",
    } satisfies CommandError;
  }
  try {
    return await invoke<ImportTextFileResult>("import_text_file");
  } catch (cause) {
    throw normalizeCommandError(cause);
  }
}

/** 弹出原生保存对话框并原子导出排版结果为 UTF-8 纯文本文件（最大 2 MiB）；演示模式拒绝。 */
export async function exportTextFile(content: string): Promise<ExportTextFileResult> {
  if (!isTauri()) {
    throw {
      code: "file_io_failed",
      message: "演示模式不支持本地文件导出（需桌面版）。",
    } satisfies CommandError;
  }
  try {
    return await invoke<ExportTextFileResult>("export_text_file", { content });
  } catch (cause) {
    throw normalizeCommandError(cause);
  }
}

/** 监听主窗口拖拽悬停事件（仅含布尔态，绝不含路径）；浏览器演示模式返回空清理函数。 */
export async function onFileDragHover(
  handler: (payload: FileDragHoverPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<FileDragHoverPayload>("file-drag-hover", (event) => {
    handler({ dragging: event.payload?.dragging === true });
  });
}

/** 监听主窗口原生文件拖放结果事件；浏览器演示模式返回空清理函数。 */
export async function onFileDropResult(
  handler: (payload: FileDropResultPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<FileDropResultPayload>("file-drop-result", (event) => {
    const raw = event.payload;
    const ok = raw?.ok === true;
    const errorCode =
      typeof raw?.errorCode === "string" && raw.errorCode in SAFE_COMMAND_ERROR_MESSAGES
        ? (raw.errorCode as CommandErrorCode)
        : null;
    handler({
      ok,
      content: ok && typeof raw?.content === "string" ? raw.content : null,
      fileName: ok && typeof raw?.fileName === "string" ? raw.fileName : null,
      errorCode,
      errorMessage:
        !ok && typeof raw?.errorMessage === "string" && raw.errorMessage.trim().length > 0
          ? raw.errorMessage
          : null,
    });
  });
}
