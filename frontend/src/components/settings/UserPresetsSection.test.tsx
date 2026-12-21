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
    expect(screen.getByTestId("user-preset-demo-hint")).toHaveTextContent(
      "演示模式不提供自定义预设（需桌面版 Rust 校验）",
    );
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
