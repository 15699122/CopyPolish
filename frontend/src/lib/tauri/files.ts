import { invoke } from "@tauri-apps/api/core";

import { isTauri } from "./core";
import {
  normalizeCommandError,
  type CommandError,
  type ExportTextFileResult,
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
