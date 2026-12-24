import { useCallback, useEffect, useMemo, useRef, useState, type RefObject } from "react";

import {
  DEFAULT_GLOBAL_HOTKEY_SETTINGS,
  DEFAULT_TRAY_SETTINGS,
  getDesktopRuntimeStatus,
  isDefaultGlobalHotkeySettings,
  isDefaultTraySettings,
  isTauri,
  onSettingsSyncedFromTray,
  type CharacterConversion,
  type BuildCapabilities,
  type ClipboardFormatOutcome,
  type DesktopRuntimeStatus,
  type DiffSegment,
  type DiffSkipReason,
  type EditorFontSize,
  type FontFamily,
  type GlobalHotkeySettings,
  type RequestHits,
  type Rule,
  type RuleHit,
  type RuleSelection,
  type ReplacementPair,
  type Preset,
  type SettingsLoadNotice,
  type ShortcutAction,
  type ShortcutBindings,
  type ThemeMode,
  type TraySettings,
  type UiScale,
  type OutputMode,
  type LayoutMode,
  type UserPreset,
  type UserSettings,
} from "@/lib/tauri";

import {
  CUSTOM_PRESET_VALUE,
  findActivePresetValue,
  userPresetToPreset,
} from "@/lib/presets";
import { useClearFeedback } from "./useClearFeedback";
import { useClipboardFormatToast } from "./useClipboardFormatToast";
import { useClipboardStatus } from "./useClipboardStatus";
import { useDiffHighlightPreference } from "./useDiffHighlightPreference";
import { useFormatter } from "./useFormatter";
import { useInputFormatting } from "./useInputFormatting";
import { useRuleCatalog } from "./useRuleCatalog";
import { useSettingsActions } from "./useSettingsActions";
import { useSettingsDialog } from "./useSettingsDialog";
import { useSettingsLoader } from "./useSettingsLoader";
import { useSettingsPersistence } from "./useSettingsPersistence";
import { useShortcuts } from "./useShortcuts";
import { useThemeAndFont } from "./useThemeAndFont";
import { useWindowControls } from "./useWindowControls";

export interface SettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  triggerRef: RefObject<HTMLButtonElement | null>;
  rules: Rule[];
  enabled: string[];
  enabledSet: Set<string>;
  theme: ThemeMode;
  font: FontFamily;
  editorFontSize: EditorFontSize;
  uiScale: UiScale;
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
  buildCapabilities: BuildCapabilities;
  settingsLoadNotices: SettingsLoadNotice[];
  appVersion: string;
  settingsStatus: "idle" | "saving" | "saved" | "error";
  settingsError: string | null;
  settingsPath: string | null;
  onToggleRule: (key: string) => void;
  onSetAll: (on: boolean) => void;
  onResetDefaults: () => void;
  onThemeChange: (theme: ThemeMode) => void;
  onFollowSystemChange: (follow: boolean) => void;
  onFontChange: (font: FontFamily) => void;
  onResetFont: () => void;
  onEditorFontSizeChange: (size: EditorFontSize) => void;
  onUiScaleChange: (scale: UiScale) => void;
  shortcutsEnabled: boolean;
  shortcutBindings: ShortcutBindings;
  onShortcutsEnabledChange: (enabled: boolean) => void;
  onSaveShortcutBinding: (action: ShortcutAction, binding: string) => void;
  onResetShortcuts: () => void;
  onReplacementsChange: (replacements: ReplacementPair[]) => void;
  onConversionChange: (conversion: CharacterConversion) => void;
  presets: Preset[];
  userPresets: UserPreset[];
  onApplyPreset: (preset: Preset) => void;
  onSaveUserPreset: (name: string) => void;
  onDeleteUserPreset: (name: string) => void;
  onImportUserPresets: (mergedPresets: UserPreset[]) => void;
  restoreLastInput: boolean;
  onRestoreLastInputChange: (enabled: boolean) => void;
  onClearSavedInput: () => void;
  outputMode: OutputMode;
  layoutMode: LayoutMode;
  onOutputModeChange: (mode: OutputMode) => void;
  onLayoutModeChange: (mode: LayoutMode) => void;
  globalHotkey: GlobalHotkeySettings;
  onGlobalHotkeyChange: (next: GlobalHotkeySettings) => void;
  tray: TraySettings;
  onTrayChange: (next: TraySettings) => void;
  desktopRuntimeStatus: DesktopRuntimeStatus;
  isDemoMode: boolean;
}

export interface UseAppControllerResult {
  isDemoMode: boolean;
  rules: Rule[];
  enabledSet: Set<string>;
  output: string;
  ruleHits: RuleHit[];
  requestHits: RequestHits;
  totalChanges: number;
  diff: DiffSegment[] | null;
  diffSkipped: DiffSkipReason | null;
  diffHighlight: boolean;
  onToggleDiffHighlight: () => void;
  error: string | null;
  isFormatting: boolean;
  lastFormatDuration: number | null;
  input: string;
  onInputChange: (input: string) => void;
  canUndo: boolean;
  onUndoInput: () => void;
  onFormatNow: () => void;
  outputMode: OutputMode;
  layoutMode: LayoutMode;
  onOutputModeChange: (mode: OutputMode) => void;
  onLayoutModeChange: (mode: LayoutMode) => void;
  presets: Preset[];
  userPresets: UserPreset[];
  activePresetValue: string;
  onQuickPresetChange: (value: string) => void;
  copied: boolean;
  copyOutput: () => void;
  copyAndClear: () => Promise<void>;
  cleared: boolean;
  onClear: () => void;
  clipboardToast: ClipboardFormatOutcome | null;
  settingsDialogProps: SettingsDialogProps;
  onMinimize: () => Promise<void>;
  onToggleMaximize: () => Promise<void>;
  onClose: () => Promise<void>;
  onHeaderMouseDown: (event: React.MouseEvent<HTMLElement>) => void;
}

/**
 * 主界面控制器：编排格式化、设置、输入、快捷键、窗口等子 hook，
 * 计算 SettingsDialog 的派生 props，使 App 仅负责渲染。
 */
export function useAppController(): UseAppControllerResult {
  // ---- 1. 弹窗与前端 UI 偏好 ----
  const dialog = useSettingsDialog();
  const diffHighlightPref = useDiffHighlightPreference();
  const isDemoMode = !isTauri();
  const clipboardToast = useClipboardFormatToast();
  const [desktopRuntimeStatus, setDesktopRuntimeStatus] = useState<DesktopRuntimeStatus>({
    trayActive: false,
    trayError: null,
    hotkeyStatus: "disabled",
    hotkeyBinding: null,
    hotkeyError: null,
  });

  // ---- 2. 格式化 ----
  const rulesRef = useRef<Rule[]>([]);
  const getRuleSelection = useMemo(
    () => (selected: string[]): RuleSelection => {
      const ruleCount = rulesRef.current.length;
      if (selected.length === 0) return { mode: "none" };
      if (selected.length === ruleCount && ruleCount > 0) return { mode: "all" };
      return { mode: "only", keys: selected };
    },
    [],
  );
  const formatter = useFormatter({
    getSelection: getRuleSelection,
    includeDiff: !isDemoMode && diffHighlightPref.enabled,
  });

  // ---- 3. 剪贴板 ----
  const clipboard = useClipboardStatus({
    getText: () => formatter.output,
    onError: formatter.reportError,
    resetMs: 1200,
  });

  // ---- 4. 设置加载 ----
  const settings = useSettingsLoader({
    onRestoreInput: (restoredInput, restoredEnabled, restoredReplacements, restoredConversion) => {
      setInputRef.current(restoredInput);
      formatter.scheduleFormat(restoredInput, restoredEnabled, undefined, {
        replacements: restoredReplacements,
        conversion: restoredConversion,
      });
    },
    onLoadError: formatter.reportError,
  });
  const effectiveConversion = settings.buildCapabilities.simplifiedTradConversion
    ? settings.conversion
    : "none";

  // ---- 5. 规则目录 ----
  const rules = useRuleCatalog({ loadSettings: settings.loadSettings, onError: formatter.reportError });
  rulesRef.current = rules.rules;

  // ---- 6. 持久化 ----
  // 隐私默认：未开启“恢复上次输入”时，任何持久化路径的 last_input 一律清空，
  // 用户正文不进入 rules.yaml（后端保存入口也有同语义的强制归一化兜底）。
  const inputRef = useRef("");
  const sanitizePersistPatch = useCallback(
    (patch: Partial<UserSettings> = {}): Partial<UserSettings> => ({
      ...patch,
      restore_last_input: settings.restoreLastInput,
      last_input: settings.restoreLastInput ? (patch.last_input ?? inputRef.current) : "",
    }),
    [settings.restoreLastInput],
  );
  const currentSettingsRef = useRef<() => UserSettings>(() => ({
    enabled: [],
    last_input: "",
    restore_last_input: false,
    theme: "system",
    font: "system",
    editor_font_size: "normal",
    ui_scale: "normal",
    output_mode: "realtime",
    layout_mode: "auto",
    replacements: settings.replacements,
    conversion: effectiveConversion,
    ...(settings.userPresets.length > 0 ? { user_presets: settings.userPresets } : {}),
    shortcuts: { enabled: false, bindings: {} as ShortcutBindings },
  }));
  const persistence = useSettingsPersistence({
    getSettings: () => currentSettingsRef.current(),
    isHydrated: settings.isHydrated,
    debounceMs: 800,
  });

  // ---- Refs：设置加载回调需要在输入 hook 创建前可用 ----
  const setInputRef = useRef<(input: string) => void>(() => {});

  // ---- 7. 输入 ----
  const input = useInputFormatting({
    enabled: settings.enabled,
    replacements: settings.replacements,
    conversion: effectiveConversion,
    outputMode: settings.outputMode,
    scheduleFormat: formatter.scheduleFormat,
    schedulePersist: (patch) => persistence.schedulePersist(sanitizePersistPatch(patch)),
  });
  setInputRef.current = input.setInput;
  inputRef.current = input.input;

  // ---- 8. 设置动作 ----
  const actions = useSettingsActions({
    rules: rules.rules,
    enabled: settings.enabled,
    enabledSet: new Set(settings.enabled),
    input: input.input,
    setEnabled: settings.setEnabled,
    setTheme: settings.setTheme,
    setFont: settings.setFont,
    setEditorFontSize: settings.setEditorFontSize,
    setUiScale: settings.setUiScale,
    setOutputMode: settings.setOutputMode,
    setLayoutMode: settings.setLayoutMode,
    replacements: settings.replacements,
    buildCapabilities: settings.buildCapabilities,
    setReplacements: settings.setReplacements,
    conversion: effectiveConversion,
    setConversion: settings.setConversion,
    userPresets: settings.userPresets,
    setUserPresets: settings.setUserPresets,
    setGlobalHotkey: settings.setGlobalHotkey,
    setTray: settings.setTray,
    setShortcutsEnabled: settings.setShortcutsEnabled,
    setShortcutBindings: settings.setShortcutBindings,
    shortcutsEnabled: settings.shortcutsEnabled,
    shortcutBindings: settings.shortcutBindings,
    restoreLastInput: settings.restoreLastInput,
    onRestoreLastInputChange: settings.setRestoreLastInput,
    scheduleFormat: formatter.scheduleFormat,
    persistSettings: persistence.persistSettings,
  });

  // ---- 9. 清空反馈 ----
  const clear = useClearFeedback({
    clearInput: () => {
      input.recordClearSnapshot();
      input.setInput("");
    },
    clearOutput: formatter.clearOutput,
    cancelFormat: formatter.cancelFormat,
    clearError: formatter.clearError,
    persistEmptyInput: () =>
      persistence.schedulePersist(sanitizePersistPatch({ enabled: settings.enabled, last_input: "" })),
    durationMs: 250,
  });

  const copyAndClear = useCallback(async () => {
    const copiedSuccessfully = await clipboard.copy();
    if (copiedSuccessfully) clear.clear();
  }, [clear.clear, clipboard.copy]);

  // 清除已保存的正文：关闭恢复开关并立即持久化，确保 rules.yaml 不再保留旧内容。
  const clearSavedInput = useCallback(() => {
    settings.setRestoreLastInput(false);
    // 直接持久化，不经过 sanitizePersistPatch，因为要强制写入 restore_last_input: false
    persistence.schedulePersist({ restore_last_input: false, last_input: "" });
  }, [settings.setRestoreLastInput, persistence.schedulePersist]);

  // ---- 10. 主题/字体应用到 DOM ----
  useThemeAndFont({
    theme: settings.theme,
    font: settings.font,
    editorFontSize: settings.editorFontSize,
    uiScale: settings.uiScale,
  });

  // ---- 11. 窗口控制与桌面运行态刷新 ----
  const windowControls = useWindowControls({ onError: formatter.reportError });
  useEffect(() => {
    if (isDemoMode) return;
    let active = true;
    const refresh = () => {
      void getDesktopRuntimeStatus()
        .then((status) => {
          if (active) setDesktopRuntimeStatus(status);
        })
        .catch(() => {
          // 忽略运行态读取异常，避免影响主编辑流程。
        });
    };
    refresh();
    if (persistence.settingsStatus === "saved" || dialog.open) {
      const timer = window.setTimeout(refresh, 150);
      return () => {
        active = false;
        window.clearTimeout(timer);
      };
    }
    return () => {
      active = false;
    };
  }, [isDemoMode, persistence.settingsStatus, dialog.open]);

  // ---- 11.5 托盘预设切换同步（仅更新内存态与重排，绝不调用 persistSettings 避免循环回写） ----
  const outputModeRef = useRef(settings.outputMode);
  outputModeRef.current = settings.outputMode;
  const conversionAvailableRef = useRef(settings.buildCapabilities.simplifiedTradConversion);
  conversionAvailableRef.current = settings.buildCapabilities.simplifiedTradConversion;

  useEffect(() => {
    if (isDemoMode) return;
    let active = true;
    let unlisten: (() => void) | undefined;

    void onSettingsSyncedFromTray((snapshot) => {
      if (!active) return;
      persistence.cancelScheduledPersist();
      const nextConversion = conversionAvailableRef.current ? snapshot.conversion : "none";
      settings.setEnabled(snapshot.enabled);
      settings.setReplacements(snapshot.replacements);
      settings.setConversion(nextConversion);
      if (outputModeRef.current === "realtime") {
        formatter.scheduleFormat(inputRef.current, snapshot.enabled, 0, {
          replacements: snapshot.replacements,
          conversion: nextConversion,
        });
      }
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [
    formatter.scheduleFormat,
    isDemoMode,
    persistence.cancelScheduledPersist,
    settings.setConversion,
    settings.setEnabled,
    settings.setReplacements,
  ]);

  const activePresetValue = useMemo(
    () =>
      findActivePresetValue({
        enabled: settings.enabled,
        replacements: settings.replacements,
        conversion: effectiveConversion,
        rules: rules.rules,
        presets: rules.presets,
        userPresets: settings.userPresets,
        conversionAvailable: settings.buildCapabilities.simplifiedTradConversion,
      }),
    [
      effectiveConversion,
      rules.presets,
      rules.rules,
      settings.buildCapabilities.simplifiedTradConversion,
      settings.enabled,
      settings.replacements,
      settings.userPresets,
    ],
  );

  const onQuickPresetChange = useCallback(
    (value: string) => {
      if (value === CUSTOM_PRESET_VALUE) return;
      if (value.startsWith("builtin:")) {
        const key = value.slice("builtin:".length);
        const target = rules.presets.find((preset) => preset.key === key);
        if (target) actions.onApplyPreset(target);
        return;
      }
      if (value.startsWith("user:")) {
        const name = value.slice("user:".length);
        const target = settings.userPresets.find((preset) => preset.name === name);
        if (target) actions.onApplyPreset(userPresetToPreset(target));
      }
    },
    [actions.onApplyPreset, rules.presets, settings.userPresets],
  );

  // ---- 12. 快捷键 ----
  const formatNow = useCallback(() => {
    formatter.scheduleFormat(input.input, settings.enabled, 0, {
      replacements: settings.replacements,
      conversion: effectiveConversion,
    });
  }, [
    effectiveConversion,
    formatter.scheduleFormat,
    input.input,
    settings.enabled,
    settings.replacements,
  ]);

  useShortcuts({
    enabled: settings.shortcutsEnabled,
    bindings: settings.shortcutBindings,
    onFormatNow: formatNow,
    onCopyOutput: clipboard.copy,
    onOpenSettings: () => dialog.onOpenChange(true),
  });

  // ---- 派生：currentSettings ----
  const currentSettings = useCallback(
    (next: Partial<UserSettings> = {}): UserSettings => ({
      enabled: settings.enabled,
      last_input: input.input,
      theme: settings.theme,
      font: settings.font,
      editor_font_size: settings.editorFontSize,
      ui_scale: settings.uiScale,
      output_mode: settings.outputMode,
      layout_mode: settings.layoutMode,
      shortcuts: { enabled: settings.shortcutsEnabled, bindings: settings.shortcutBindings },
      replacements: settings.replacements,
      conversion: effectiveConversion,
      ...(settings.userPresets.length > 0 ? { user_presets: settings.userPresets } : {}),
      ...(!isDefaultGlobalHotkeySettings(settings.globalHotkey)
        ? { global_hotkey: settings.globalHotkey }
        : {}),
      ...(!isDefaultTraySettings(settings.tray) ? { tray: settings.tray } : {}),
      ...next,
    }),
    [
      settings.enabled,
      settings.theme,
      settings.font,
      settings.editorFontSize,
      settings.uiScale,
      settings.outputMode,
      settings.layoutMode,
      settings.shortcutsEnabled,
      settings.shortcutBindings,
      settings.replacements,
      settings.userPresets,
      settings.globalHotkey,
      settings.tray,
      effectiveConversion,
      input.input,
    ],
  );
  currentSettingsRef.current = currentSettings;

  // ---- 派生：SettingsDialog props ----
  const settingsDialogProps = useMemo<SettingsDialogProps>(
    () => ({
      open: dialog.open,
      onOpenChange: dialog.onOpenChange,
      triggerRef: dialog.triggerRef,
      rules: rules.rules,
      enabled: settings.enabled,
      enabledSet: new Set(settings.enabled),
      theme: settings.theme,
      font: settings.font,
      editorFontSize: settings.editorFontSize,
      uiScale: settings.uiScale,
      replacements: settings.replacements,
      conversion: effectiveConversion,
      buildCapabilities: settings.buildCapabilities,
      settingsLoadNotices: settings.settingsLoadNotices,
      appVersion: settings.appVersion,
      settingsStatus: persistence.settingsStatus,
      settingsError: persistence.settingsError,
      settingsPath: settings.settingsPath,
      onToggleRule: actions.onToggleRule,
      onSetAll: actions.onSetAll,
      onResetDefaults: actions.onResetDefaults,
      onThemeChange: actions.onThemeChange,
      onFollowSystemChange: actions.onFollowSystemChange,
      onFontChange: actions.onFontChange,
      onResetFont: actions.onResetFont,
      onEditorFontSizeChange: actions.onEditorFontSizeChange,
      onUiScaleChange: actions.onUiScaleChange,
      shortcutsEnabled: settings.shortcutsEnabled,
      shortcutBindings: settings.shortcutBindings,
      onShortcutsEnabledChange: actions.onShortcutsEnabledChange,
      onSaveShortcutBinding: actions.onSaveShortcutBinding,
      onResetShortcuts: actions.onResetShortcuts,
      onReplacementsChange: actions.onReplacementsChange,
      onConversionChange: actions.onConversionChange,
      restoreLastInput: settings.restoreLastInput,
      onRestoreLastInputChange: actions.onRestoreLastInputChange,
      onClearSavedInput: clearSavedInput,
      presets: rules.presets,
      userPresets: settings.userPresets,
      onApplyPreset: actions.onApplyPreset,
      onSaveUserPreset: actions.onSaveUserPreset,
      onDeleteUserPreset: actions.onDeleteUserPreset,
      onImportUserPresets: actions.onImportUserPresets,
      outputMode: settings.outputMode,
      layoutMode: settings.layoutMode,
      onOutputModeChange: actions.onOutputModeChange,
      onLayoutModeChange: actions.onLayoutModeChange,
      globalHotkey: settings.globalHotkey ?? DEFAULT_GLOBAL_HOTKEY_SETTINGS,
      onGlobalHotkeyChange: actions.onGlobalHotkeyChange,
      tray: settings.tray ?? DEFAULT_TRAY_SETTINGS,
      onTrayChange: actions.onTrayChange,
      desktopRuntimeStatus,
      isDemoMode,
    }),
    [
      dialog.open,
      dialog.onOpenChange,
      dialog.triggerRef,
      rules.rules,
      settings.enabled,
      settings.theme,
      settings.font,
      settings.editorFontSize,
      settings.uiScale,
      settings.settingsLoadNotices,
      settings.appVersion,
      settings.settingsPath,
      settings.shortcutsEnabled,
      settings.shortcutBindings,
      settings.replacements,
      settings.conversion,
      settings.buildCapabilities,
      persistence.settingsStatus,
      persistence.settingsError,
      actions.onToggleRule,
      actions.onSetAll,
      actions.onResetDefaults,
      actions.onThemeChange,
      actions.onFollowSystemChange,
      actions.onFontChange,
      actions.onResetFont,
      actions.onEditorFontSizeChange,
      actions.onUiScaleChange,
      actions.onShortcutsEnabledChange,
      actions.onSaveShortcutBinding,
      actions.onResetShortcuts,
      actions.onReplacementsChange,
      actions.onConversionChange,
      settings.restoreLastInput,
      actions.onRestoreLastInputChange,
      clearSavedInput,
      rules.presets,
      settings.userPresets,
      actions.onApplyPreset,
      actions.onSaveUserPreset,
      actions.onDeleteUserPreset,
      actions.onImportUserPresets,
      settings.outputMode,
      settings.layoutMode,
      actions.onOutputModeChange,
      actions.onLayoutModeChange,
      settings.globalHotkey,
      actions.onGlobalHotkeyChange,
      settings.tray,
      actions.onTrayChange,
      desktopRuntimeStatus,
      isDemoMode,
    ],
  );

  const onToggleDiffHighlight = useCallback(() => {
    if (isDemoMode) return;
    const next = diffHighlightPref.toggle();
    if (next && input.input.length > 0 && formatter.outcome?.diff == null) {
      formatter.scheduleFormat(input.input, settings.enabled, 0, {
        replacements: settings.replacements,
        conversion: effectiveConversion,
        includeDiff: true,
      });
    }
  }, [
    diffHighlightPref.toggle,
    effectiveConversion,
    formatter.outcome?.diff,
    formatter.scheduleFormat,
    input.input,
    isDemoMode,
    settings.enabled,
    settings.replacements,
  ]);

  return {
    isDemoMode,
    rules: rules.rules,
    enabledSet: new Set(settings.enabled),
    output: formatter.output,
    ruleHits: formatter.outcome?.ruleHits ?? [],
    requestHits: formatter.outcome?.requestHits ?? { replacements: 0, conversion: 0 },
    totalChanges: formatter.outcome?.totalChanges ?? 0,
    diff: formatter.outcome?.diff ?? null,
    diffSkipped: formatter.outcome?.diffSkipped ?? null,
    diffHighlight: diffHighlightPref.enabled,
    onToggleDiffHighlight,
    error: formatter.error,
    isFormatting: formatter.isFormatting,
    lastFormatDuration: formatter.lastFormatDuration,
    input: input.input,
    onInputChange: input.onInputChange,
    canUndo: input.canUndo,
    onUndoInput: () => {
      input.onUndoInput();
    },
    onFormatNow: formatNow,
    outputMode: settings.outputMode,
    layoutMode: settings.layoutMode,
    onOutputModeChange: actions.onOutputModeChange,
    onLayoutModeChange: actions.onLayoutModeChange,
    presets: rules.presets,
    userPresets: settings.userPresets,
    activePresetValue,
    onQuickPresetChange,
    copied: clipboard.copied,
    copyOutput: clipboard.copy,
    copyAndClear,
    cleared: clear.cleared,
    onClear: clear.clear,
    clipboardToast,
    settingsDialogProps,
    onMinimize: windowControls.onMinimize,
    onToggleMaximize: windowControls.onToggleMaximize,
    onClose: windowControls.onClose,
    onHeaderMouseDown: windowControls.onHeaderMouseDown,
  };
}
