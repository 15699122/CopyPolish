import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { GlobalHotkeySection } from "./GlobalHotkeySection";
import {
  DEFAULT_GLOBAL_HOTKEY_SETTINGS,
  DEFAULT_SHORTCUT_SETTINGS,
  type DesktopRuntimeStatus,
} from "@/lib/tauri";

const disabledStatus: DesktopRuntimeStatus = {
  trayActive: false,
  trayError: null,
  hotkeyStatus: "disabled",
  hotkeyBinding: null,
  hotkeyError: null,
};

describe("GlobalHotkeySection", () => {
  it("disables all controls and shows notice in demo mode", () => {
    render(
      <GlobalHotkeySection
        globalHotkey={DEFAULT_GLOBAL_HOTKEY_SETTINGS}
        shortcutsEnabled={true}
        shortcutBindings={DEFAULT_SHORTCUT_SETTINGS.bindings}
        presets={[]}
        userPresets={[]}
        runtimeStatus={disabledStatus}
        isDemoMode={true}
        onChange={vi.fn()}
      />,
    );
    expect(screen.getByTestId("global-hotkey-demo-notice")).toBeInTheDocument();
    expect(screen.getByTestId("global-hotkey-toggle")).toBeDisabled();
    expect(screen.getByTestId("global-hotkey-edit")).toBeDisabled();
    expect(screen.getByTestId("global-hotkey-target-select")).toBeDisabled();
  });

  it("allows enabling, changing target presets, and recording valid binding", () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <GlobalHotkeySection
        globalHotkey={DEFAULT_GLOBAL_HOTKEY_SETTINGS}
        shortcutsEnabled={true}
        shortcutBindings={DEFAULT_SHORTCUT_SETTINGS.bindings}
        presets={[
          {
            key: "pdf-cleaning",
            name: "PDF 粘贴清洗",
            description: "清洗 PDF",
            selection: { mode: "defaults" },
            replacements: [],
            conversion: "none",
          },
        ]}
        userPresets={[
          {
            name: "我的预设",
            enabled: [],
            replacements: [],
            conversion: "none",
          },
        ]}
        runtimeStatus={disabledStatus}
        isDemoMode={false}
        onChange={onChange}
      />,
    );

    fireEvent.click(screen.getByTestId("global-hotkey-toggle"));
    expect(onChange).toHaveBeenCalledWith({
      ...DEFAULT_GLOBAL_HOTKEY_SETTINGS,
      enabled: true,
    });

    rerender(
      <GlobalHotkeySection
        globalHotkey={{ ...DEFAULT_GLOBAL_HOTKEY_SETTINGS, enabled: true }}
        shortcutsEnabled={true}
        shortcutBindings={DEFAULT_SHORTCUT_SETTINGS.bindings}
        presets={[
          {
            key: "pdf-cleaning",
            name: "PDF 粘贴清洗",
            description: "清洗 PDF",
            selection: { mode: "defaults" },
            replacements: [],
            conversion: "none",
          },
        ]}
        userPresets={[
          {
            name: "我的预设",
            enabled: [],
            replacements: [],
            conversion: "none",
          },
        ]}
        runtimeStatus={{
          trayActive: false,
          trayError: null,
          hotkeyStatus: "unsupported",
          hotkeyBinding: "CtrlOrCmd+Alt+Shift+KeyF",
          hotkeyError: "当前桌面会话（Wayland）不支持应用级全局热键。",
        }}
        isDemoMode={false}
        onChange={onChange}
      />,
    );

    expect(screen.getByTestId("global-hotkey-status")).toHaveTextContent("Wayland");

    fireEvent.change(screen.getByTestId("global-hotkey-target-select"), {
      target: { value: "user:我的预设" },
    });
    expect(onChange).toHaveBeenCalledWith({
      ...DEFAULT_GLOBAL_HOTKEY_SETTINGS,
      enabled: true,
      target: "user:我的预设",
    });

    const editBtn = screen.getByTestId("global-hotkey-edit");
    fireEvent.click(editBtn);
    fireEvent.keyDown(editBtn, { code: "KeyC", ctrlKey: true });
    expect(screen.getByTestId("global-hotkey-status")).toHaveTextContent("至少两个修饰键");

    fireEvent.keyDown(editBtn, { code: "KeyC", ctrlKey: true, shiftKey: true });
    expect(onChange).not.toHaveBeenCalledWith(
      expect.objectContaining({ binding: "CtrlOrCmd+Shift+KeyC" }),
    );
    expect(screen.getByTestId("global-hotkey-status")).toHaveTextContent("复制结果");

    fireEvent.keyDown(editBtn, { code: "KeyP", ctrlKey: true, altKey: true, shiftKey: true });
    expect(onChange).toHaveBeenCalledWith({
      ...DEFAULT_GLOBAL_HOTKEY_SETTINGS,
      enabled: true,
      binding: "CtrlOrCmd+Shift+Alt+KeyP",
    });
  });
});
