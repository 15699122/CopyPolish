import { useCallback } from "react";

import type {
  BuildCapabilities,
  CharacterConversion,
  EditorFontSize,
  FontFamily,
  GlobalHotkeySettings,
  LayoutMode,
  OutputMode,
  Preset,
  ReplacementPair,
  Rule,
  ShortcutAction,
  ShortcutBindings,
  ThemeMode,
  TraySettings,
  UiScale,
  UserPreset,
  UserSettings,
} from "@/lib/tauri";

import { usePreferenceActions } from "./usePreferenceActions";
import { useRuleAndPresetActions } from "./useRuleAndPresetActions";

export interface UseSettingsActionsOptions {
  rules: Rule[];
  enabled: string[];
  enabledSet: Set<string>;
  input: string;
  setEnabled: (enabled: string[]) => void;
  setTheme: (theme: ThemeMode) => void;
  setFont: (font: FontFamily) => void;
  setEditorFontSize: (size: EditorFontSize) => void;
  setUiScale: (scale: UiScale) => void;
  outputMode?: OutputMode;
  setOutputMode?: (mode: OutputMode) => void;
  setLayoutMode?: (mode: LayoutMode) => void;
  replacements?: ReplacementPair[];
  buildCapabilities?: BuildCapabilities;
  setReplacements?: (replacements: ReplacementPair[]) => void;
  conversion?: CharacterConversion;
  setConversion?: (conversion: CharacterConversion) => void;
  userPresets?: UserPreset[];
  setUserPresets?: (presets: UserPreset[]) => void;
  setGlobalHotkey?: (next: GlobalHotkeySettings) => void;
  setTray?: (next: TraySettings) => void;
  setShortcutsEnabled: (enabled: boolean) => void;
  setShortcutBindings: (bindings: ShortcutBindings) => void;
  shortcutsEnabled: boolean;
  shortcutBindings: ShortcutBindings;
  restoreLastInput: boolean;
  onRestoreLastInputChange: (enabled: boolean) => void;
  scheduleFormat: (
    input: string,
    enabled: string[],
    delayOverride?: number,
    options?: { replacements?: ReplacementPair[]; conversion?: CharacterConversion },
  ) => void;
  persistSettings: (patch?: Partial<UserSettings>) => void;
}

export interface UseSettingsActionsResult {
  onToggleRule: (key: string) => void;
  onSetAll: (on: boolean) => void;
  onResetDefaults: () => void;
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
  onReplacementsChange: (replacements: ReplacementPair[]) => void;
  onConversionChange: (conversion: CharacterConversion) => void;
  onApplyPreset: (preset: Preset) => void;
  onSaveUserPreset: (name: string) => void;
  onDeleteUserPreset: (name: string) => void;
  onImportUserPresets: (mergedPresets: UserPreset[]) => void;
  onGlobalHotkeyChange: (next: GlobalHotkeySettings) => void;
  onTrayChange: (next: TraySettings) => void;
  onRestoreLastInputChange: (enabled: boolean) => void;
  onClearSavedInput: () => void;
}

/** 设置窗口动作聚合器：组合规则/预设与外观/桌面偏好子 hook，保持外部契约不变。 */
export function useSettingsActions({
  rules,
  enabled,
  enabledSet,
  input,
  setEnabled,
  setTheme,
  setFont,
  setEditorFontSize,
  setUiScale,
  outputMode = "realtime",
  setOutputMode,
  setLayoutMode,
  replacements,
  buildCapabilities,
  setReplacements,
  conversion,
  setConversion,
  userPresets,
  setUserPresets,
  setGlobalHotkey,
  setTray,
  setShortcutsEnabled,
  setShortcutBindings,
  shortcutsEnabled,
  shortcutBindings,
  restoreLastInput: _restoreLastInput,
  onRestoreLastInputChange,
  scheduleFormat,
  persistSettings,
}: UseSettingsActionsOptions): UseSettingsActionsResult {
  const activeReplacements = replacements ?? [];
  const activeConversion = conversion ?? "none";
  const activeUserPresets = userPresets ?? [];
  const conversionAvailable = buildCapabilities?.simplifiedTradConversion ?? false;
  const effectiveConversion = conversionAvailable ? activeConversion : "none";

  const scheduleIfRealtime = useCallback(
    (
      nextInput: string,
      nextEnabled: string[],
      options: { replacements?: ReplacementPair[]; conversion?: CharacterConversion },
    ) => {
      if (outputMode === "realtime") scheduleFormat(nextInput, nextEnabled, 0, options);
    },
    [outputMode, scheduleFormat],
  );

  const ruleAndPreset = useRuleAndPresetActions({
    rules,
    enabled,
    enabledSet,
    input,
    activeReplacements,
    effectiveConversion,
    conversionAvailable,
    activeUserPresets,
    setEnabled,
    setReplacements,
    setConversion,
    setUserPresets,
    scheduleIfRealtime,
    persistSettings,
  });

  const preference = usePreferenceActions({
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
  });

  return {
    ...ruleAndPreset,
    ...preference,
  };
}
