import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

import { UserPresetsSection } from "@/components/settings/UserPresetsSection";

function setTauriMode(enabled: boolean) {
  if (enabled) {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {},
      configurable: true,
      writable: true,
    });
  } else {
    delete (window as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  }
}

describe("UserPresetsSection", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("disables save in demo mode and shows hint", () => {
    setTauriMode(false);
    render(
      <UserPresetsSection
        userPresets={[]}
        onApplyPreset={vi.fn()}
        onSaveUserPreset={vi.fn()}
        onDeleteUserPreset={vi.fn()}
      />,
    );
    expect(screen.getByTestId("user-preset-save")).toBeDisabled();
    expect(screen.getByTestId("user-preset-export-all")).toBeDisabled();
    expect(screen.getByTestId("user-preset-import-toggle")).toBeDisabled();
    expect(screen.getByTestId("user-preset-demo-hint")).toHaveTextContent(
      "演示模式不提供自定义预设（需桌面版 Rust 校验）",
    );
  });

  it("exports preset JSON to clipboard and imports valid JSON with conflict feedback", async () => {
    setTauriMode(true);
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    });

    const existing = [
      {
        name: "已有预设",
        enabled: ["spacing.cjk-latin"],
        replacements: [],
        conversion: "none" as const,
      },
    ];
    const onImport = vi.fn();
    render(
      <UserPresetsSection
        userPresets={existing}
        onApplyPreset={vi.fn()}
        onSaveUserPreset={vi.fn()}
        onDeleteUserPreset={vi.fn()}
        onImportUserPresets={onImport}
      />,
    );

    // 导出全部 JSON
    invokeMock.mockResolvedValueOnce('{"version":1,"presets":[{"name":"已有预设"}]}');
    fireEvent.click(screen.getByTestId("user-preset-export-all"));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("export_user_presets_json", { presets: existing });
      expect(writeText).toHaveBeenCalledWith('{"version":1,"presets":[{"name":"已有预设"}]}');
      expect(screen.getByTestId("user-preset-notice")).toHaveTextContent("已复制全部 1 条预设 JSON");
    });

    // 打开导入面板并导入（含 1 条成功 + 1 条重名跳过 + 1 条未知规则剔除）
    fireEvent.click(screen.getByTestId("user-preset-import-toggle"));
    const merged = [
      ...existing,
      {
        name: "导入预设",
        enabled: ["spacing.cjk-latin"],
        replacements: [],
        conversion: "s2twp" as const,
      },
    ];
    invokeMock.mockResolvedValueOnce({
      presets: merged,
      importedNames: ["导入预设"],
      skippedConflicts: ["已有预设"],
      droppedUnknownRules: 1,
    });
    fireEvent.change(screen.getByTestId("user-preset-import-input"), {
      target: { value: '{"version":1,"presets":[]}' },
    });
    fireEvent.click(screen.getByTestId("user-preset-import-confirm"));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("import_user_presets_json", {
        json: '{"version":1,"presets":[]}',
        existing,
      });
      expect(onImport).toHaveBeenCalledWith(merged);
      expect(screen.getByTestId("user-preset-notice")).toHaveTextContent(
        "已导入 1 条预设；跳过重名预设（未覆盖）：已有预设；已忽略 1 条未知规则。",
      );
    });

    // 全部重名冲突时不触发覆盖，显示显式错误提示
    fireEvent.click(screen.getByTestId("user-preset-import-toggle"));
    invokeMock.mockResolvedValueOnce({
      presets: existing,
      importedNames: [],
      skippedConflicts: ["已有预设"],
      droppedUnknownRules: 0,
    });
    fireEvent.change(screen.getByTestId("user-preset-import-input"), {
      target: { value: '{"version":1,"presets":[{"name":"已有预设"}]}' },
    });
    fireEvent.click(screen.getByTestId("user-preset-import-confirm"));

    await waitFor(() => {
      expect(screen.getByTestId("user-preset-error")).toHaveTextContent(
        "未导入任何预设：以下预设与现有预设重名（已跳过，未覆盖）：已有预设",
      );
    });
    expect(onImport).toHaveBeenCalledTimes(1);
  });

  it("validates name via Rust command and saves, applies, and deletes preset", async () => {
    setTauriMode(true);
    invokeMock.mockResolvedValueOnce("公众号排版");
    const onSave = vi.fn();
    const onApply = vi.fn();
    const onDelete = vi.fn();

    const { rerender } = render(
      <UserPresetsSection
        userPresets={[]}
        onApplyPreset={onApply}
        onSaveUserPreset={onSave}
        onDeleteUserPreset={onDelete}
      />,
    );

    fireEvent.change(screen.getByTestId("user-preset-name-input"), {
      target: { value: "  公众号排版  " },
    });
    fireEvent.click(screen.getByTestId("user-preset-save"));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("validate_user_preset_name", {
        name: "  公众号排版  ",
        existingNames: [],
      });
      expect(onSave).toHaveBeenCalledWith("公众号排版");
    });

    rerender(
      <UserPresetsSection
        userPresets={[
          {
            name: "公众号排版",
            enabled: ["spacing.cjk-latin"],
            replacements: [],
            conversion: "none",
          },
        ]}
        onApplyPreset={onApply}
        onSaveUserPreset={onSave}
        onDeleteUserPreset={onDelete}
      />,
    );

    fireEvent.click(screen.getByTestId("user-preset-apply-公众号排版"));
    expect(onApply).toHaveBeenCalledWith(
      expect.objectContaining({
        key: "user:公众号排版",
        name: "公众号排版",
        selection: { mode: "only", keys: ["spacing.cjk-latin"] },
      }),
    );

    fireEvent.click(screen.getByTestId("user-preset-delete-公众号排版"));
    expect(onDelete).toHaveBeenCalledWith("公众号排版");
  });
});
