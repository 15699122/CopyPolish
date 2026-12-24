import { invoke } from "@tauri-apps/api/core";

import { isTauri } from "./core";
import {
  ensureCharacterConversion,
  ensureEditorFontSize,
  ensureFontFamily,
  ensureGlobalHotkeySettings,
  ensureLayoutMode,
  ensureOutputMode,
  ensureReplacements,
  ensureRestoreLastInput,
  ensureShortcutSettings,
  ensureThemeMode,
  ensureTraySettings,
  ensureUiScale,
  ensureUserPresets,
  normalizeCommandError,
  type CommandError,
  type LoadedUserSettings,
  type PresetImportResult,
  type SettingsLoadNotice,
  type UserPreset,
  type UserSettings,
} from "./types";

const LS_SETTINGS_KEY = "ccw-formatter-settings";

function normalizeLoadedSettings(
  settings: UserSettings,
  notices: SettingsLoadNotice[],
): LoadedUserSettings {
  return {
    enabled: settings.enabled ?? [],
    last_input: settings.last_input ?? "",
    theme: ensureThemeMode(settings.theme),
    font: ensureFontFamily(settings.font),
    editor_font_size: ensureEditorFontSize(settings.editor_font_size),
    ui_scale: ensureUiScale(settings.ui_scale),
    output_mode: ensureOutputMode(settings.output_mode),
    layout_mode: ensureLayoutMode(settings.layout_mode),
    shortcuts: ensureShortcutSettings(settings.shortcuts),
    replacements: ensureReplacements(settings.replacements),
    conversion: ensureCharacterConversion(settings.conversion),
    restore_last_input: ensureRestoreLastInput(settings.restore_last_input),
    user_presets: ensureUserPresets(settings.user_presets),
    global_hotkey: ensureGlobalHotkeySettings(settings.global_hotkey),
    tray: ensureTraySettings(settings.tray),
    notices,
  };
}

/** 返回设置文件（rules.yaml）的完整路径；浏览器预览返回 null。 */
export async function getSettingsPath(): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string>("get_settings_path");
}

export async function getUserSettings(): Promise<LoadedUserSettings | null> {
  if (!isTauri()) {
    try {
      const raw = window.localStorage.getItem(LS_SETTINGS_KEY);
      if (!raw) return null;
      return normalizeLoadedSettings(JSON.parse(raw) as UserSettings, []);
    } catch {
      return null;
    }
  }
  const loaded = await invoke<{
    settings: UserSettings;
    notices: SettingsLoadNotice[];
  } | null>("get_user_settings");
  if (!loaded) return null;
  return normalizeLoadedSettings(loaded.settings, loaded.notices ?? []);
}

export async function saveUserSettings(settings: UserSettings): Promise<void> {
  if (!isTauri()) {
    try {
      window.localStorage.setItem(LS_SETTINGS_KEY, JSON.stringify(settings));
    } catch {
      // localStorage 不可用时静默忽略（预览环境）。
    }
    return;
  }
  const e2e = import.meta.env.VITE_COPYPOLISH_E2E === "true";
  if (e2e) {
    window.__COPYPOLISH_E2E__ = {
      ...window.__COPYPOLISH_E2E__,
      lastSettingsSave: settings,
      settingsSaveSequence: (window.__COPYPOLISH_E2E__?.settingsSaveSequence ?? 0) + 1,
    };
  }
  try {
    await invoke("save_user_settings", { settings });
  } catch (cause) {
    throw normalizeCommandError(cause);
  }
}

/** 导出自定义预设为版本化 JSON（不含用户正文）；浏览器演示模式拒绝。 */
export async function exportUserPresetsJson(presets: UserPreset[]): Promise<string> {
  if (!isTauri()) {
    throw {
      code: "invalid_preset_import",
      message: "演示模式不支持导出预设 JSON（需桌面版）。",
    } satisfies CommandError;
  }
  try {
    return await invoke<string>("export_user_presets_json", { presets });
  } catch (cause) {
    throw normalizeCommandError(cause);
  }
}

/** 导入并校验自定义预设 JSON（重名跳过不覆盖）；浏览器演示模式拒绝。 */
export async function importUserPresetsJson(
  json: string,
  existing: UserPreset[],
): Promise<PresetImportResult> {
  if (!isTauri()) {
    throw {
      code: "invalid_preset_import",
      message: "演示模式不支持导入预设 JSON（需桌面版 Rust 校验）。",
    } satisfies CommandError;
  }
  try {
    const result = await invoke<PresetImportResult>("import_user_presets_json", { json, existing });
    return {
      presets: ensureUserPresets(result.presets),
      importedNames: Array.isArray(result.importedNames) ? result.importedNames : [],
      skippedConflicts: Array.isArray(result.skippedConflicts) ? result.skippedConflicts : [],
      droppedUnknownRules:
        typeof result.droppedUnknownRules === "number" ? result.droppedUnknownRules : 0,
    };
  } catch (cause) {
    if (
      typeof cause === "object" &&
      cause !== null &&
      "code" in cause &&
      "message" in cause &&
      typeof (cause as CommandError).message === "string"
    ) {
      return Promise.reject(cause as CommandError);
    }
    throw normalizeCommandError(cause);
  }
}
