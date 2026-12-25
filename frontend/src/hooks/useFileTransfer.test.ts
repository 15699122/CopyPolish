import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FileDragHoverPayload, FileDropResultPayload } from "@/lib/tauri";
import { useFileTransfer } from "./useFileTransfer";

const mocks = vi.hoisted(() => ({
  importTextFile: vi.fn(),
  exportTextFile: vi.fn(),
  onFileDragHover: vi.fn(),
  onFileDropResult: vi.fn(),
}));

vi.mock("@/lib/tauri", () => ({
  importTextFile: mocks.importTextFile,
  exportTextFile: mocks.exportTextFile,
  onFileDragHover: mocks.onFileDragHover,
  onFileDropResult: mocks.onFileDropResult,
  normalizeCommandError: (cause: unknown) => {
    const code = (cause as { code?: string })?.code;
    if (code === "file_too_large") {
      return { code, message: "文件超过允许大小（2 MiB）。" };
    }
    return { code: "file_io_failed", message: "文件读写失败，请检查权限或路径后重试。" };
  },
}));

describe("useFileTransfer", () => {
  let hoverHandler: ((payload: FileDragHoverPayload) => void) | null = null;
  let dropHandler: ((payload: FileDropResultPayload) => void) | null = null;
  const unlistenHover = vi.fn();
  const unlistenDrop = vi.fn();

  beforeEach(() => {
    vi.clearAllMocks();
    hoverHandler = null;
    dropHandler = null;
    mocks.onFileDragHover.mockImplementation(
      async (handler: (payload: FileDragHoverPayload) => void) => {
        hoverHandler = handler;
        return unlistenHover;
      },
    );
    mocks.onFileDropResult.mockImplementation(
      async (handler: (payload: FileDropResultPayload) => void) => {
        dropHandler = handler;
        return unlistenDrop;
      },
    );
  });

  it("演示模式下不订阅拖放事件且悬停态恒为 false", () => {
    const recordUndoSnapshot = vi.fn();
    const onApplyImportedText = vi.fn();

    const { result } = renderHook(() =>
      useFileTransfer({
        isDemoMode: true,
        output: "输出",
        recordUndoSnapshot,
        onApplyImportedText,
      }),
    );

    expect(result.current.isDragHovering).toBe(false);
    expect(mocks.onFileDragHover).not.toHaveBeenCalled();
    expect(mocks.onFileDropResult).not.toHaveBeenCalled();
  });

  it("桌面模式下响应悬停事件并在卸载时清理监听", async () => {
    const { result, unmount } = renderHook(() =>
      useFileTransfer({
        isDemoMode: false,
        output: "",
        recordUndoSnapshot: vi.fn(),
        onApplyImportedText: vi.fn(),
      }),
    );

    await waitFor(() => expect(hoverHandler).not.toBeNull());
    expect(result.current.isDragHovering).toBe(false);

    act(() => {
      hoverHandler?.({ dragging: true });
    });
    expect(result.current.isDragHovering).toBe(true);

    act(() => {
      hoverHandler?.({ dragging: false });
    });
    expect(result.current.isDragHovering).toBe(false);

    unmount();
    expect(unlistenHover).toHaveBeenCalledTimes(1);
    expect(unlistenDrop).toHaveBeenCalledTimes(1);
  });

  it("拖放成功先记录撤销快照再应用正文并展示文件名提示", async () => {
    const order: string[] = [];
    const recordUndoSnapshot = vi.fn(() => order.push("undo"));
    const onApplyImportedText = vi.fn((text: string) => order.push(`apply:${text}`));

    const { result } = renderHook(() =>
      useFileTransfer({
        isDemoMode: false,
        output: "",
        recordUndoSnapshot,
        onApplyImportedText,
      }),
    );

    await waitFor(() => expect(dropHandler).not.toBeNull());

    act(() => {
      hoverHandler?.({ dragging: true });
      dropHandler?.({
        ok: true,
        content: "新文本",
        fileName: "notes.md",
        errorCode: null,
        errorMessage: null,
      });
    });

    expect(result.current.isDragHovering).toBe(false);
    expect(order).toEqual(["undo", "apply:新文本"]);
    expect(result.current.fileNotice).toEqual({
      tone: "info",
      message: "已导入文件：notes.md",
    });
  });

  it("拖放失败展示错误提示且不覆盖当前正文也不污染撤销栈", async () => {
    const recordUndoSnapshot = vi.fn();
    const onApplyImportedText = vi.fn();

    const { result } = renderHook(() =>
      useFileTransfer({
        isDemoMode: false,
        output: "",
        recordUndoSnapshot,
        onApplyImportedText,
      }),
    );

    await waitFor(() => expect(dropHandler).not.toBeNull());

    act(() => {
      hoverHandler?.({ dragging: true });
      dropHandler?.({
        ok: false,
        content: null,
        fileName: null,
        errorCode: "file_too_large",
        errorMessage: "文件超过允许大小（2 MiB）。",
      });
    });

    expect(result.current.isDragHovering).toBe(false);
    expect(recordUndoSnapshot).not.toHaveBeenCalled();
    expect(onApplyImportedText).not.toHaveBeenCalled();
    expect(result.current.fileNotice).toEqual({
      tone: "error",
      message: "文件超过允许大小（2 MiB）。",
    });
  });
});
