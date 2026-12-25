import { useCallback, useEffect, useRef, useState } from "react";

import { exportTextFile, importTextFile, normalizeCommandError } from "@/lib/tauri";

export interface FileTransferNotice {
  tone: "info" | "error";
  message: string;
}

export interface UseFileTransferOptions {
  isDemoMode: boolean;
  output: string;
  recordUndoSnapshot: () => void;
  onApplyImportedText: (content: string) => void;
}

export interface UseFileTransferResult {
  fileNotice: FileTransferNotice | null;
  isFileBusy: boolean;
  onImportFile: () => Promise<void>;
  onExportFile: () => Promise<void>;
}

/** 管理显式纯文本文件导入/导出流程，导入前记录内存撤销快照并展示安全提示。 */
export function useFileTransfer({
  isDemoMode,
  output,
  recordUndoSnapshot,
  onApplyImportedText,
}: UseFileTransferOptions): UseFileTransferResult {
  const [fileNotice, setFileNotice] = useState<FileTransferNotice | null>(null);
  const [isFileBusy, setIsFileBusy] = useState(false);
  const timerRef = useRef<number | null>(null);

  const showNotice = useCallback((notice: FileTransferNotice, durationMs: number) => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
    }
    setFileNotice(notice);
    timerRef.current = window.setTimeout(() => {
      setFileNotice(null);
      timerRef.current = null;
    }, durationMs);
  }, []);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  const onImportFile = useCallback(async () => {
    if (isDemoMode || isFileBusy) return;
    setIsFileBusy(true);
    try {
      const result = await importTextFile();
      if (result.cancelled || result.content === null) {
        return;
      }
      recordUndoSnapshot();
      onApplyImportedText(result.content);
      showNotice(
        {
          tone: "info",
          message: result.fileName ? `已导入文件：${result.fileName}` : "已导入纯文本文件。",
        },
        4000,
      );
    } catch (cause) {
      showNotice({ tone: "error", message: normalizeCommandError(cause).message }, 5000);
    } finally {
      setIsFileBusy(false);
    }
  }, [isDemoMode, isFileBusy, onApplyImportedText, recordUndoSnapshot, showNotice]);

  const onExportFile = useCallback(async () => {
    if (isDemoMode || isFileBusy || !output) return;
    setIsFileBusy(true);
    try {
      const result = await exportTextFile(output);
      if (result.cancelled) {
        return;
      }
      showNotice(
        {
          tone: "info",
          message: result.fileName ? `已导出文件：${result.fileName}` : "已导出排版结果。",
        },
        4000,
      );
    } catch (cause) {
      showNotice({ tone: "error", message: normalizeCommandError(cause).message }, 5000);
    } finally {
      setIsFileBusy(false);
    }
  }, [isDemoMode, isFileBusy, output, showNotice]);

  return {
    fileNotice,
    isFileBusy,
    onImportFile,
    onExportFile,
  };
}
