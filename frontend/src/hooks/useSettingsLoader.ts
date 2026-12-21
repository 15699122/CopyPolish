import { useCallback, useEffect, useRef, useState } from "react";

import {
  DEFAULT_GLOBAL_HOTKEY_SETTINGS,
  DEFAULT_SHORTCUT_SETTINGS,
  DEFAULT_TRAY_SETTINGS,
  getBuildCapabilities,
  getAppVersion,
  getSettingsPath,
  getUserSettings,
  type EditorFontSize,
  type FontFamily,
  type GlobalHotkeySettings,
  type LoadedUserSettings,
  type CharacterConversion,
  type BuildCapabilities,
  type ReplacementPair,
  type Rule,
  type SettingsLoadNotice,
  type ShortcutBindings,
  type ThemeMode,
  type TraySettings,
  type UiScale,
  type OutputMode,
  type LayoutMode,
  type UserPreset,
} from "@/lib/tauri";

export interface UseSettingsLoaderOptions {
  onRestoreInput: (
    input: string,
    enabled: string[],
    replacements: ReplacementPair[],
    conversion: CharacterConversion,
  ) => void;
  onLoadError: (cause: unknown) => void;
}

export interface UseSettingsLoaderResult {
  buildCapabilities: BuildCapabilities;
  enabled: string[];
  setEnabled: (enabled: string[]) => void;
  theme: ThemeMode;
  setTheme: (theme: ThemeMode) => void;
  font: FontFamily;
  setFont: (font: FontFamily) => void;
  editorFontSize: EditorFontSize;
  setEditorFontSize: (size: EditorFontSize) => void;
  uiScale: UiScale;
  setUiScale: (scale: UiScale) => void;
  outputMode: OutputMode;
  setOutputMode: (mode: OutputMode) => void;
  layoutMode: LayoutMode;
  setLayoutMode: (mode: LayoutMode) => void;
  shortcutsEnabled: boolean;
  setShortcutsEnabled: (enabled: boolean) => void;
  shortcutBindings: ShortcutBindings;
  setShortcutBindings: (bindings: ShortcutBindings) => void;
  replacements: ReplacementPair[];
  setReplacements: (replacements: ReplacementPair[]) => void;
  conversion: CharacterConversion;
  setConversion: (conversion: CharacterConversion) => void;
  userPresets: UserPreset[];
  setUserPresets: (presets: UserPreset[]) => void;
  globalHotkey: GlobalHotkeySettings;
  setGlobalHotkey: (next: GlobalHotkeySettings) => void;
  tray: TraySettings;
  setTray: (next: TraySettings) => void;
  /** 启动时恢复上次输入的隐私开关（默认关闭）。 */
  restoreLastInput: boolean;
  setRestoreLastInput: (enabled: boolean) => void;
  settingsLoadNotices: SettingsLoadNotice[];
  settingsPath: string | null;
  appVersion: string;
  isHydrated: () => boolean;
  loadSettings: (rules: Rule[], defaults: string[]) => Promise<void>;
}

/** 设置初始化、恢复提醒及设置元数据加载；保存生命周期由 useSettingsPersistence 负责。 */
export function useSettingsLoader({
  onRestoreInput,
  onLoadError,
}: UseSettingsLoaderOptions): UseSettingsLoaderResult {
  const [enabled, setEnabled] = useState<string[]>([]);
  const [theme, setTheme] = useState<ThemeMode>("system");
  const [font, setFont] = useState<FontFamily>("system");
  const [editorFontSize, setEditorFontSize] = useState<EditorFontSize>("normal");
  const [uiScale, setUiScale] = useState<UiScale>("normal");
  const [outputMode, setOutputMode] = useState<OutputMode>("realtime");
  const [layoutMode, setLayoutMode] = useState<LayoutMode>("auto");
  const [shortcutsEnabled, setShortcutsEnabled] = useState(DEFAULT_SHORTCUT_SETTINGS.enabled);
  const [shortcutBindings, setShortcutBindings] = useState<ShortcutBindings>(
    DEFAULT_SHORTCUT_SETTINGS.bindings,
  );
  const [replacements, setReplacements] = useState<ReplacementPair[]>([]);
  const [conversion, setConversion] = useState<CharacterConversion>("none");
  const [userPresets, setUserPresets] = useState<UserPreset[]>([]);
  const [globalHotkey, setGlobalHotkey] = useState<GlobalHotkeySettings>(
    DEFAULT_GLOBAL_HOTKEY_SETTINGS,
  );
  const [tray, setTray] = useState<TraySettings>(DEFAULT_TRAY_SETTINGS);
  const [restoreLastInput, setRestoreLastInput] = useState(false);
  const [settingsLoadNotices, setSettingsLoadNotices] = useState<SettingsLoadNotice[]>([]);
  const [settingsPath, setSettingsPath] = useState<string | null>(null);
  const [appVersion, setAppVersion] = useState(__APP_VERSION__);
  const [buildCapabilities, setBuildCapabilities] = useState<BuildCapabilities>({
    simplifiedTradConversion: false,
  });

  const hydratedRef = useRef(false);
  const loadingRef = useRef(false);
  const mountedRef = useRef(true);
  const callbacksRef = useRef({ onRestoreInput, onLoadError });
  callbacksRef.current = { onRestoreInput, onLoadError };

  useEffect(() => {
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadSettings = useCallback(async (rules: Rule[], defaults: string[]) => {
    if (loadingRef.current || hydratedRef.current) return;
    loadingRef.current = true;

    try {
      let saved: LoadedUserSettings | null = null;
      let capabilities: BuildCapabilities = { simplifiedTradConversion: false };
      try {
        capabilities = await getBuildCapabilities();
        if (mountedRef.current) setBuildCapabilities(capabilities);
        if (import.meta.env.VITE_COPYPOLISH_E2E === "true") {
          window.__COPYPOLISH_E2E__ = {
            ...window.__COPYPOLISH_E2E__,
            buildCapabilities: capabilities,
          };
        }
      } catch {
        // 能力查询失败时按默认构建处理，避免静默承诺可选能力。
        if (import.meta.env.VITE_COPYPOLISH_E2E === "true") {
          window.__COPYPOLISH_E2E__ = {
            ...window.__COPYPOLISH_E2E__,
            buildCapabilities: { simplifiedTradConversion: false },
          };
        }
      }
      try {
        saved = await getUserSettings();
      } catch {
        saved = null;
      }
      if (!mountedRef.current) return;

      try {
        const path = await getSettingsPath();
        if (mountedRef.current && path) setSettingsPath(path);
      } catch {
        // 路径获取失败不影响主流程；保存错误会在保存时展示。
      }
      try {
        const version = await getAppVersion();
        if (mountedRef.current) setAppVersion(version);
      } catch {
        // 读取版本失败时保留构建时注入的浏览器回退版本。
      }
      if (!mountedRef.current) return;

      if (saved && Array.isArray(saved.enabled)) {
        const restoredConversion = capabilities.simplifiedTradConversion
          ? saved.conversion ?? "none"
          : "none";
        const restoredEnabled = saved.enabled.filter((key) =>
          rules.some((rule) => rule.key === key),
        );
        setEnabled(restoredEnabled);
        setTheme(saved.theme);
        setFont(saved.font);
        setEditorFontSize(saved.editor_font_size ?? "normal");
        setUiScale(saved.ui_scale ?? "normal");
        setOutputMode(saved.output_mode ?? "realtime");
        setLayoutMode(saved.layout_mode ?? "auto");
        if (saved.shortcuts) {
          setShortcutsEnabled(saved.shortcuts.enabled);
          setShortcutBindings(saved.shortcuts.bindings);
        }
        setReplacements(saved.replacements ?? []);
        setConversion(restoredConversion);
        setUserPresets(saved.user_presets ?? []);
        if (saved.global_hotkey) setGlobalHotkey(saved.global_hotkey);
        if (saved.tray) setTray(saved.tray);
        setSettingsLoadNotices(saved.notices ?? []);
        // 隐私默认：仅当用户显式开启“恢复上次输入”时才把正文放回输入框。
        const allowRestoreInput = saved.restore_last_input === true;
        setRestoreLastInput(allowRestoreInput);
        if (allowRestoreInput && saved.last_input) {
          callbacksRef.current.onRestoreInput(
            saved.last_input,
            restoredEnabled,
            saved.replacements ?? [],
            restoredConversion,
          );
        }
      } else {
        setEnabled(defaults.filter((key) => rules.some((rule) => rule.key === key)));
      }
      hydratedRef.current = true;
    } catch (cause) {
      if (mountedRef.current) {
        hydratedRef.current = true;
        callbacksRef.current.onLoadError(cause);
      }
    }
  }, []);

  return {
    buildCapabilities,
    enabled,
    setEnabled,
    theme,
    setTheme,
    font,
    setFont,
    editorFontSize,
    setEditorFontSize,
    uiScale,
    setUiScale,
    outputMode,
    setOutputMode,
    layoutMode,
    setLayoutMode,
    shortcutsEnabled,
    setShortcutsEnabled,
    shortcutBindings,
    setShortcutBindings,
    replacements,
    setReplacements,
    conversion,
    setConversion,
    userPresets,
    setUserPresets,
    globalHotkey,
    setGlobalHotkey,
    tray,
    setTray,
    restoreLastInput,
    setRestoreLastInput,
    settingsLoadNotices,
    settingsPath,
    appVersion,
    isHydrated: () => hydratedRef.current,
    loadSettings,
  };
}