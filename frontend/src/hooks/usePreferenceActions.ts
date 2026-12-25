import { useCallback } from "react";

import {
  DEFAULT_SHORTCUT_SETTINGS,
  type CharacterConversion,
  type EditorFontSize,
  type FontFamily,
  type GlobalHotkeySettings,
  type LayoutMode,
  type OutputMode,
  type ReplacementPair,
  type ShortcutAction,
  type ShortcutBindings,
  type ThemeMode,
  type TraySettings,
  type UiScale,
  type UserSettings,
} from "@/lib/tauri";

export interface UsePreferenceActionsOptions {
  enabled: string[];
  input: string;
  activeReplacements: ReplacementPair[];
  effectiveConversion: CharacterConversion;
  setTheme: (theme: ThemeMode) => void;
  setFont: (font: FontFamily) => void;
  setEditorFontSize: (size: EditorFontSize) => void;
  setUiScale: (scale: UiScale) => void;
  setOutputMode?: (mode: OutputMode) => void;
  setLayoutMode?: (mode: LayoutMode) => void;
  setGlobalHotkey?: (next: GlobalHotkeySettings) => void;
  setTray?: (next: TraySettings) => void;
  setShortcutsEnabled: (enabled: boolean) => void;
  setShortcutBindings: (bindings: ShortcutBindings) => void;
  shortcutsEnabled: boolean;
  shortcutBindings: ShortcutBindings;
  onRestoreLastInputChange: (enabled: boolean) => void;
  scheduleFormat: (
    input: string,
    enabled: string[],
    delayOverride?: number,
    options?: { replacements?: ReplacementPair[]; conversion?: CharacterConversion },
  ) => void;
  persistSettings: (patch?: Partial<UserSettings>) => void;
}

export interface UsePreferenceActionsResult {
  onThemeChange: (theme: ThemeMode) => void;
  onFollowSystemChange: (follow: boolean) => void;
  onFontChange: (font: FontFamily) => void;
  onResetFont: () => void;
  onEditorFontSizeChange: (size: EditorFontSize) => void;
  onUiScaleChange: (scale: UiScale) => void;
  onOutputModeChange: (mode: OutputMode) => void;
  onLayoutModeChange: (mode: LayoutMode) => void;
  onShortcutsEnabledChange: (enabled: boolean) => void;
  onSaveShortcutBinding: (action: ShortcutAction, binding: string) => void;
  onResetShortcuts: () => void;
  onGlobalHotkeyChange: (next: GlobalHotkeySettings) => void;
  onTrayChange: (next: TraySettings) => void;
  onRestoreLastInputChange: (enabled: boolean) => void;
  onClearSavedInput: () => void;
}

/** 外观、布局、输出模式、快捷键、隐私恢复、全局热键与托盘偏好设置动作。 */
export function usePreferenceActions({
  enabled,
  input,
  activeReplacements,
  effectiveConversion,
  setTheme,
  setFont,
  setEditorFontSize,
  setUiScale,
  setOutputMode,
  setLayoutMode,
  setGlobalHotkey,
  setTray,
  setShortcutsEnabled,
  setShortcutBindings,
  shortcutsEnabled,
  shortcutBindings,
  onRestoreLastInputChange,
  scheduleFormat,
  persistSettings,
}: UsePreferenceActionsOptions): UsePreferenceActionsResult {
  const onThemeChange = useCallback(
    (nextTheme: ThemeMode) => {
      setTheme(nextTheme);
      persistSettings({ theme: nextTheme });
    },
    [persistSettings, setTheme],
  );

  const onFollowSystemChange = useCallback(
    (follow: boolean) => {
      if (follow) {
        onThemeChange("system");
        return;
      }
      const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      onThemeChange(prefersDark ? "dark" : "light");
    },
    [onThemeChange],
  );

  const onFontChange = useCallback(
    (nextFont: FontFamily) => {
      setFont(nextFont);
      persistSettings({ font: nextFont });
    },
    [persistSettings, setFont],
  );

  const onResetFont = useCallback(() => onFontChange("system"), [onFontChange]);

  const onEditorFontSizeChange = useCallback(
    (nextSize: EditorFontSize) => {
      setEditorFontSize(nextSize);
      persistSettings({ editor_font_size: nextSize });
    },
    [persistSettings, setEditorFontSize],
  );

  const onUiScaleChange = useCallback(
    (nextScale: UiScale) => {
      setUiScale(nextScale);
      persistSettings({ ui_scale: nextScale });
    },
    [persistSettings, setUiScale],
  );

  const onOutputModeChange = useCallback(
    (nextMode: OutputMode) => {
      setOutputMode?.(nextMode);
      persistSettings({ output_mode: nextMode });
      if (nextMode === "realtime") {
        scheduleFormat(input, enabled, 0, {
          replacements: activeReplacements,
          conversion: effectiveConversion,
        });
      }
    },
    [
      activeReplacements,
      effectiveConversion,
      enabled,
      input,
      persistSettings,
      scheduleFormat,
      setOutputMode,
    ],
  );

  const onLayoutModeChange = useCallback(
    (nextMode: LayoutMode) => {
      setLayoutMode?.(nextMode);
      persistSettings({ layout_mode: nextMode });
    },
    [persistSettings, setLayoutMode],
  );

  const onShortcutsEnabledChange = useCallback(
    (nextEnabled: boolean) => {
      setShortcutsEnabled(nextEnabled);
      persistSettings({ shortcuts: { enabled: nextEnabled, bindings: shortcutBindings } });
    },
    [persistSettings, setShortcutsEnabled, shortcutBindings],
  );

  const onSaveShortcutBinding = useCallback(
    (action: ShortcutAction, binding: string) => {
      const nextBindings = { ...shortcutBindings, [action]: binding };
      setShortcutBindings(nextBindings);
      persistSettings({ shortcuts: { enabled: shortcutsEnabled, bindings: nextBindings } });
    },
    [persistSettings, setShortcutBindings, shortcutBindings, shortcutsEnabled],
  );

  const onResetShortcuts = useCallback(() => {
    const next = {
      enabled: DEFAULT_SHORTCUT_SETTINGS.enabled,
      bindings: { ...DEFAULT_SHORTCUT_SETTINGS.bindings },
    } satisfies UserSettings["shortcuts"];
    setShortcutsEnabled(next.enabled);
    setShortcutBindings(next.bindings);
    persistSettings({ shortcuts: next });
  }, [persistSettings, setShortcutBindings, setShortcutsEnabled]);

  const handleRestoreLastInputChange = useCallback(
    (nextRestore: boolean) => {
      onRestoreLastInputChange?.(nextRestore);
      // 关闭“恢复上次输入”时，立即清空已保存的正文，避免旧内容残留在 rules.yaml；
      // 开启时，当前编辑器内容作为初始已保存正文，后续由防抖持久化继续更新。
      persistSettings({ restore_last_input: nextRestore, last_input: nextRestore ? input : "" });
    },
    [onRestoreLastInputChange, input, persistSettings],
  );

  const handleClearSavedInput = useCallback(() => {
    onRestoreLastInputChange(false);
    persistSettings({ restore_last_input: false, last_input: "" });
  }, [onRestoreLastInputChange, persistSettings]);

  const onGlobalHotkeyChange = useCallback(
    (next: GlobalHotkeySettings) => {
      setGlobalHotkey?.(next);
      persistSettings({ global_hotkey: next });
    },
    [persistSettings, setGlobalHotkey],
  );

  const onTrayChange = useCallback(
    (next: TraySettings) => {
      const normalized: TraySettings = {
        enabled: next.enabled,
        close_to_tray: next.enabled && next.close_to_tray,
      };
      setTray?.(normalized);
      persistSettings({ tray: normalized });
    },
    [persistSettings, setTray],
  );

  return {
    onThemeChange,
    onFollowSystemChange,
    onFontChange,
    onResetFont,
    onEditorFontSizeChange,
    onUiScaleChange,
    onOutputModeChange,
    onLayoutModeChange,
    onShortcutsEnabledChange,
    onSaveShortcutBinding,
    onResetShortcuts,
    onGlobalHotkeyChange,
    onTrayChange,
    onRestoreLastInputChange: handleRestoreLastInputChange,
    onClearSavedInput: handleClearSavedInput,
  };
}
