import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/**
 * Tauri command 薄封装（唯一合法入口）。
 * 与 src-tauri/src/commands.rs 中注册的命令一一对应；
 * 通过受控的 Rust command 访问本地引擎，而不是直接暴露任意后端调用。
 *
 * 浏览器预览回退：当页面运行在普通浏览器（无 Tauri 运行时）时，
 * 用内置的最小 JS 实现兜底，便于脱离 Rust 开发 UI；打包后在 Tauri 内
 * 统一走 invoke 到 Rust 引擎。
 */

export interface Rule {
  key: string;
  section: string;
  name: string;
  description?: string;
  example: { before: string; after: string };
  kind?: "cleanup" | "conversion" | "typography";
  risk?: "safe" | "contextual" | "destructive";
  disputed: boolean;
  default: boolean;
}

export interface ReplacementPair {
  from: string;
  to: string;
  active: boolean;
  is_regex?: boolean;
}

export interface ReplacementIssue {
  index: number;
  code: string;
  message: string;
}

export interface UserPreset {
  name: string;
  enabled: string[];
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
}

export type CharacterConversion = "none" | "t2s" | "s2t" | "s2twp" | "tw2sp" | "s2hk";

export interface BuildCapabilities {
  simplifiedTradConversion: boolean;
}

export type CommandErrorCode =
  | "input_too_large"
  | "too_many_rules"
  | "too_many_replacements"
  | "replacement_too_large"
  | "invalid_regex"
  | "regex_too_complex"
  | "too_many_regex_replacements"
  | "invalid_preset_name"
  | "invalid_preset_import"
  | "settings_too_large"
  | "settings_invalid"
  | "settings_permission_denied"
  | "settings_path_unsafe"
  | "internal";

export interface CommandError {
  code: CommandErrorCode;
  message: string;
}

const SAFE_COMMAND_ERROR_MESSAGES: Record<CommandErrorCode, string> = {
  input_too_large: "输入文本超过允许大小（10 MiB）。",
  too_many_rules: "启用的规则数量超过允许上限。",
  too_many_replacements: "自定义替换项数量超过允许上限。",
  replacement_too_large: "自定义替换项字段超过允许大小。",
  invalid_regex: "正则替换无效，请检查语法与捕获组引用。",
  regex_too_complex: "正则替换过于复杂，超出允许的编译大小限制。",
  too_many_regex_replacements: "正则替换项数量超过允许上限（32 条）。",
  invalid_preset_name: "预设名称无效。",
  invalid_preset_import: "预设 JSON 导入失败，请检查格式后重试。",
  settings_too_large: "设置文件超过允许大小。",
  settings_invalid: "设置文件无效，已拒绝写入。",
  settings_permission_denied: "没有权限保存设置文件。",
  settings_path_unsafe: "设置路径不安全，已拒绝写入。",
  internal: "操作失败，请检查输入后重试。",
};

/** 将 Tauri/运行时异常归一化为不泄露正文、路径或底层错误的稳定前端异常。 */
export function normalizeCommandError(cause: unknown): CommandError {
  if (typeof cause === "object" && cause !== null) {
    const candidate = cause as Partial<CommandError>;
    if (typeof candidate.code === "string" && candidate.code in SAFE_COMMAND_ERROR_MESSAGES) {
      const code = candidate.code as CommandErrorCode;
      return { code, message: SAFE_COMMAND_ERROR_MESSAGES[code] };
    }
  }
  return { code: "internal", message: SAFE_COMMAND_ERROR_MESSAGES.internal };
}

export interface FormatRequest {
  text: string;
  selection: RuleSelection;
  replacements?: ReplacementPair[];
  conversion?: CharacterConversion;
}

export interface RuleHit {
  key: string;
  count: number;
}

export interface RequestHits {
  replacements: number;
  conversion: number;
}

export type DiffOp = "equal" | "insert" | "delete";

export interface DiffSegment {
  op: DiffOp;
  text: string;
}

export type DiffSkipReason = "tooLarge" | "timeout" | "demo";

export interface FormatOutcome {
  text: string;
  ruleHits: RuleHit[];
  requestHits: RequestHits;
  totalChanges: number;
  diff: DiffSegment[] | null;
  diffSkipped: DiffSkipReason | null;
}

export interface FormatDetailedOptions {
  includeDiff?: boolean;
}

export interface Preset {
  key: string;
  name: string;
  description: string;
  selection: RuleSelection;
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
}

export type RuleSelection =
  | { mode: "all" }
  | { mode: "defaults" }
  | { mode: "only"; keys: string[] }
  | { mode: "none" };

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** 返回当前应用版本；打包应用读取 Tauri manifest，浏览器预览回退到 Vite 注入版本。 */
export async function getAppVersion(): Promise<string> {
  if (!isTauri()) return __APP_VERSION__;
  return getVersion();
}

// 浏览器回退：不维护规则副本。桌面端的规则列表与排版完全由 Rust 注册表
// 驱动；浏览器预览只提供最小化的空格/标点演示效果，用于 UI 开发，
// 不代表桌面端完整引擎行为。
function fallbackFormat(text: string): string {
  const cjk = "[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]";
  return text
    .replace(new RegExp(`(?<=${cjk})(?=[A-Za-z])`, "g"), " ")
    .replace(new RegExp(`(?<=[A-Za-z])(?=${cjk})`, "g"), " ")
    .replace(new RegExp(`(?<=${cjk})(?=\\d)`, "g"), " ")
    .replace(new RegExp(`(?<=\\d)(?=${cjk})`, "g"), " ")
    // 上标结尾的科学单位片段（如 mg·mL⁻¹）与中文之间的边界，对齐桌面端
    // spacing.cjk-latin 的 break_superscript_unit_boundaries 行为。
    .replace(
      new RegExp(`(?<=[\\u00b9\\u00b2\\u00b3\\u2070-\\u209f])(?=${cjk})`, "g"),
      " ",
    )
    .replace(/\s+([，。；：！？、）】》」』])/g, "$1")
    .replace(/([，。；：！？、））】》」』])\s+/g, "$1");
}

export async function formatText(request: FormatRequest): Promise<string> {
  if (!isTauri()) {
    if (request.selection.mode === "none") return request.text;
    return fallbackFormat(request.text);
  }
  const payload = {
    text: request.text,
    selection: request.selection,
    replacements: request.replacements ?? null,
    conversion: request.conversion ?? null,
  };
  const e2e = import.meta.env.VITE_COPYPOLISH_E2E === "true";
  if (e2e) {
    window.__COPYPOLISH_E2E__ = {
      ...window.__COPYPOLISH_E2E__,
      lastFormatRequest: payload,
      lastFormatResult: undefined,
      lastFormatError: undefined,
    };
  }
  try {
    const result = await invoke<string>("format_text", payload);
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatResult: result,
        lastFormatError: undefined,
      };
    }
    return result;
  } catch (cause) {
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatError: normalizeCommandError(cause),
      };
    }
    throw normalizeCommandError(cause);
  }
}

export async function formatTextDetailed(
  request: FormatRequest,
  options: FormatDetailedOptions = {},
): Promise<FormatOutcome> {
  if (!isTauri()) {
    const text = request.selection.mode === "none" ? request.text : fallbackFormat(request.text);
    return {
      text,
      ruleHits: [],
      requestHits: { replacements: 0, conversion: 0 },
      totalChanges: 0,
      diff: null,
      diffSkipped: "demo",
    };
  }
  const payload = {
    text: request.text,
    selection: request.selection,
    replacements: request.replacements ?? null,
    conversion: request.conversion ?? null,
    includeDiff: options.includeDiff ?? false,
  };
  const e2e = import.meta.env.VITE_COPYPOLISH_E2E === "true";
  if (e2e) {
    window.__COPYPOLISH_E2E__ = {
      ...window.__COPYPOLISH_E2E__,
      lastFormatRequest: payload,
      lastFormatResult: undefined,
      lastFormatOutcome: undefined,
      lastFormatError: undefined,
    };
  }
  try {
    const outcome = await invoke<FormatOutcome>("format_text_detailed", payload);
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatResult: outcome.text,
        lastFormatOutcome: outcome,
        lastFormatError: undefined,
      };
    }
    return outcome;
  } catch (cause) {
    if (e2e) {
      window.__COPYPOLISH_E2E__ = {
        ...window.__COPYPOLISH_E2E__,
        lastFormatError: normalizeCommandError(cause),
      };
    }
    throw normalizeCommandError(cause);
  }
}

/** 浏览器预览为演示模式：规则列表由桌面端注册表提供，此处返回空列表。 */
export async function getRules(): Promise<Rule[]> {
  if (!isTauri()) return [];
  return invoke<Rule[]>("get_rules");
}

export async function getEnabledDefaults(): Promise<string[]> {
  if (!isTauri()) return [];
  return invoke<string[]>("get_enabled_defaults");
}

/** 返回 Rust 内置工作流预设；浏览器预览不伪造预设内容。 */
export async function getPresets(): Promise<Preset[]> {
  if (!isTauri()) return [];
  return invoke<Preset[]>("get_presets");
}

/** 返回当前构建是否包含可选的简繁转换实现。浏览器预览不宣称该能力。 */
export async function getBuildCapabilities(): Promise<BuildCapabilities> {
  if (!isTauri()) return { simplifiedTradConversion: false };
  return invoke<BuildCapabilities>("get_build_capabilities");
}

/** 逐条校验自定义替换项（供 GUI 行内错误提示）；浏览器演示模式不伪造 Rust 校验。 */
export async function validateReplacements(
  replacements: ReplacementPair[],
): Promise<ReplacementIssue[]> {
  if (!isTauri()) return [];
  return invoke<ReplacementIssue[]>("validate_replacements", { replacements });
}

/** 校验自定义预设名称；浏览器演示模式直接拒绝。 */
export async function validateUserPresetName(
  name: string,
  existingNames: string[],
): Promise<string> {
  if (!isTauri()) {
    throw {
      code: "invalid_preset_name",
      message: "演示模式不提供自定义预设（需桌面版 Rust 校验）。",
    } satisfies CommandError;
  }
  try {
    return await invoke<string>("validate_user_preset_name", { name, existingNames });
  } catch (cause) {
    if (typeof cause === "object" && cause !== null && "message" in cause && typeof (cause as CommandError).message === "string") {
      throw { code: "invalid_preset_name", message: (cause as CommandError).message } satisfies CommandError;
    }
    throw normalizeCommandError(cause);
  }
}

export interface PresetImportResult {
  presets: UserPreset[];
  importedNames: string[];
  skippedConflicts: string[];
  droppedUnknownRules: number;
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
      droppedUnknownRules: typeof result.droppedUnknownRules === "number" ? result.droppedUnknownRules : 0,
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


// ---------------------------------------------------------------------------
// 用户设置持久化（由 Rust 端保存在 exe 同目录的 rules.yaml；
// 浏览器预览时回退到 localStorage）。
// ---------------------------------------------------------------------------

export type ThemeMode = "system" | "light" | "dark";
export type FontFamily = "system" | "microsoft-yahei" | "pingfang" | "noto-sans-cjk" | "simsun" | "simhei";
export type EditorFontSize = "small" | "normal" | "large" | "x-large";
export type UiScale = "compact" | "small" | "normal" | "large" | "x-large";
export type OutputMode = "realtime" | "manual";
export type LayoutMode = "auto" | "horizontal" | "vertical";
export type ShortcutAction = "format_now" | "copy_output" | "open_settings";
export type ShortcutBindings = Record<ShortcutAction, string>;

export interface ShortcutSettings {
  enabled: boolean;
  bindings: ShortcutBindings;
}

export const DEFAULT_SHORTCUT_SETTINGS: ShortcutSettings = {
  enabled: true,
  bindings: {
    format_now: "CtrlOrCmd+Enter",
    copy_output: "CtrlOrCmd+Shift+KeyC",
    open_settings: "CtrlOrCmd+Comma",
  },
};

export type SettingsLoadNotice =
  | "legacy_settings_detected"
  | "legacy_settings_corrupt"
  | "primary_settings_corrupt_recovered_from_backup"
  | "primary_settings_corrupt_no_usable_backup"
  | "backup_settings_corrupt"
  | "using_app_data_fallback"
  | "user_presets_sanitized"
  | "desktop_settings_sanitized";

export interface GlobalHotkeySettings {
  enabled: boolean;
  binding: string;
  target: string;
}

export interface TraySettings {
  enabled: boolean;
  close_to_tray: boolean;
}

export const DEFAULT_GLOBAL_HOTKEY_SETTINGS: GlobalHotkeySettings = {
  enabled: false,
  binding: "CtrlOrCmd+Alt+Shift+KeyF",
  target: "current",
};

export const DEFAULT_TRAY_SETTINGS: TraySettings = {
  enabled: false,
  close_to_tray: false,
};

export function isDefaultGlobalHotkeySettings(value: GlobalHotkeySettings): boolean {
  return (
    value.enabled === DEFAULT_GLOBAL_HOTKEY_SETTINGS.enabled &&
    value.binding === DEFAULT_GLOBAL_HOTKEY_SETTINGS.binding &&
    value.target === DEFAULT_GLOBAL_HOTKEY_SETTINGS.target
  );
}

export function isDefaultTraySettings(value: TraySettings): boolean {
  return (
    value.enabled === DEFAULT_TRAY_SETTINGS.enabled &&
    value.close_to_tray === DEFAULT_TRAY_SETTINGS.close_to_tray
  );
}

export type HotkeyStatus = "disabled" | "active" | "failed" | "unsupported";

export interface DesktopRuntimeStatus {
  trayActive: boolean;
  trayError: string | null;
  hotkeyStatus: HotkeyStatus;
  hotkeyBinding: string | null;
  hotkeyError: string | null;
}

export type ClipboardFormatStatus =
  | "formatted"
  | "unchanged"
  | "skipped_empty"
  | "skipped_non_text"
  | "skipped_too_large"
  | "busy"
  | "error";

export interface ClipboardFormatOutcome {
  status: ClipboardFormatStatus;
  totalChanges: number;
  message: string;
  errorCode?: string;
}

/** 读取桌面端托盘与全局热键运行态；浏览器演示模式返回静态默认态。 */
export async function getDesktopRuntimeStatus(): Promise<DesktopRuntimeStatus> {
  if (!isTauri()) {
    return {
      trayActive: false,
      trayError: null,
      hotkeyStatus: "disabled",
      hotkeyBinding: null,
      hotkeyError: null,
    };
  }
  return invoke<DesktopRuntimeStatus>("get_desktop_runtime_status");
}

/** 显式触发一次后端剪贴板排版；浏览器演示模式返回安全提示。 */
export async function formatClipboardNow(): Promise<ClipboardFormatOutcome> {
  if (!isTauri()) {
    return {
      status: "error",
      totalChanges: 0,
      message: "浏览器演示模式不支持剪贴板全局排版。",
      errorCode: "internal",
    };
  }
  return invoke<ClipboardFormatOutcome>("format_clipboard_now");
}

/** 监听后端剪贴板排版结果事件（载荷不含正文）；浏览器演示模式返回空清理函数。 */
export async function onClipboardFormatResult(
  handler: (outcome: ClipboardFormatOutcome) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<ClipboardFormatOutcome>("clipboard-format-result", (event) => {
    handler(event.payload);
  });
}

/** 托盘切换预设后向前端广播的轻量配置快照（绝不含用户正文）。 */
export interface TraySyncedSettings {
  enabled: string[];
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
}

/** 监听托盘切换预设事件（载荷仅含配置快照）；浏览器演示模式返回空清理函数。 */
export async function onSettingsSyncedFromTray(
  handler: (snapshot: TraySyncedSettings) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<TraySyncedSettings>("settings-synced-from-tray", (event) => {
    const payload = event.payload;
    handler({
      enabled: Array.isArray(payload?.enabled)
        ? payload.enabled.filter((key): key is string => typeof key === "string")
        : [],
      replacements: ensureReplacements(payload?.replacements),
      conversion: ensureCharacterConversion(payload?.conversion),
    });
  });
}

export interface UserSettings {
  enabled: string[];
  last_input: string;
  theme: ThemeMode;
  font: FontFamily;
  editor_font_size: EditorFontSize;
  ui_scale: UiScale;
  output_mode?: OutputMode;
  layout_mode?: LayoutMode;
  shortcuts: ShortcutSettings;
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
  /** 启动时是否恢复上次输入正文（隐私开关，默认关闭；与 Rust UserSettings 对应）。 */
  restore_last_input?: boolean;
  /** 用户自定义预设（可选）。 */
  user_presets?: UserPreset[];
  /** 全局剪贴板排版热键（可选，默认关闭）。 */
  global_hotkey?: GlobalHotkeySettings;
  /** 系统托盘与关闭行为（可选，默认关闭）。 */
  tray?: TraySettings;
}

/** 隐私开关读取归一化：缺失/非法值一律按关闭处理（隐私优先默认）。 */
function ensureRestoreLastInput(value: unknown): boolean {
  return value === true;
}

export interface LoadedUserSettings extends UserSettings {
  notices: SettingsLoadNotice[];
}

const LS_SETTINGS_KEY = "ccw-formatter-settings";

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
      const parsed = JSON.parse(raw) as UserSettings;
      return {
        enabled: parsed.enabled ?? [],
        last_input: parsed.last_input ?? "",
        theme: ensureThemeMode(parsed.theme),
        font: ensureFontFamily(parsed.font),
        editor_font_size: ensureEditorFontSize(parsed.editor_font_size),
        ui_scale: ensureUiScale(parsed.ui_scale),
        output_mode: ensureOutputMode(parsed.output_mode),
        layout_mode: ensureLayoutMode(parsed.layout_mode),
        shortcuts: ensureShortcutSettings(parsed.shortcuts),
        replacements: ensureReplacements(parsed.replacements),
        conversion: ensureCharacterConversion(parsed.conversion),
        restore_last_input: ensureRestoreLastInput(parsed.restore_last_input),
        user_presets: ensureUserPresets(parsed.user_presets),
        global_hotkey: ensureGlobalHotkeySettings(parsed.global_hotkey),
        tray: ensureTraySettings(parsed.tray),
        notices: [],
      };
    } catch {
      return null;
    }
  }
  const loaded = await invoke<{
    settings: UserSettings;
    notices: SettingsLoadNotice[];
  } | null>("get_user_settings");
  if (!loaded) return null;
  const settings = loaded.settings;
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
    notices: loaded.notices ?? [],
  };
}

/** 旧设置缺少 shortcuts 字段时回退为启用 + 默认绑定；未知动作 key 一并补齐。 */
function ensureShortcutSettings(value: unknown): ShortcutSettings {
  const fallback = DEFAULT_SHORTCUT_SETTINGS;
  if (typeof value !== "object" || value === null) return fallback;
  const raw = value as Partial<ShortcutSettings>;
  const bindings =
    typeof raw.bindings === "object" && raw.bindings !== null
      ? { ...fallback.bindings, ...(raw.bindings as ShortcutBindings) }
      : { ...fallback.bindings };
  return { enabled: raw.enabled ?? true, bindings };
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

function ensureThemeMode(value: unknown): ThemeMode {
  if (value === "light" || value === "dark") return value;
  return "system";
}

export function ensureFontFamily(value: unknown): FontFamily {
  if (
    value === "microsoft-yahei" ||
    value === "pingfang" ||
    value === "noto-sans-cjk" ||
    value === "simsun" ||
    value === "simhei"
  ) {
    return value;
  }
  return "system";
}

function ensureEditorFontSize(value: unknown): EditorFontSize {
  if (value === "small" || value === "large" || value === "x-large") return value;
  return "normal";
}

function ensureUiScale(value: unknown): UiScale {
  if (value === "compact" || value === "small" || value === "large" || value === "x-large") {
    return value;
  }
  return "normal";
}

function ensureOutputMode(value: unknown): OutputMode {
  return value === "manual" ? "manual" : "realtime";
}

function ensureLayoutMode(value: unknown): LayoutMode {
  if (value === "horizontal" || value === "vertical") return value;
  return "auto";
}

function ensureCharacterConversion(value: unknown): CharacterConversion {
  if (
    value === "t2s" ||
    value === "s2t" ||
    value === "s2twp" ||
    value === "tw2sp" ||
    value === "s2hk"
  ) {
    return value;
  }
  return "none";
}

function ensureReplacements(value: unknown): ReplacementPair[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter((item): item is Partial<ReplacementPair> => typeof item === "object" && item !== null)
    .map((item) => ({
      from: typeof item.from === "string" ? item.from : "",
      to: typeof item.to === "string" ? item.to : "",
      active: typeof item.active === "boolean" ? item.active : true,
      ...(item.is_regex === true ? { is_regex: true } : {}),
    }));
}

function ensureUserPresets(value: unknown): UserPreset[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter((item): item is Partial<UserPreset> => typeof item === "object" && item !== null && typeof item.name === "string" && item.name.trim().length > 0)
    .map((item) => ({
      name: item.name!.trim(),
      enabled: Array.isArray(item.enabled) ? item.enabled.filter((k): k is string => typeof k === "string") : [],
      replacements: ensureReplacements(item.replacements),
      conversion: ensureCharacterConversion(item.conversion),
    }));
}

function ensureGlobalHotkeySettings(value: unknown): GlobalHotkeySettings {
  if (typeof value !== "object" || value === null) return { ...DEFAULT_GLOBAL_HOTKEY_SETTINGS };
  const raw = value as Partial<GlobalHotkeySettings>;
  return {
    enabled: raw.enabled === true,
    binding:
      typeof raw.binding === "string" && raw.binding.trim().length > 0
        ? raw.binding.trim()
        : DEFAULT_GLOBAL_HOTKEY_SETTINGS.binding,
    target:
      typeof raw.target === "string" && raw.target.trim().length > 0
        ? raw.target.trim()
        : DEFAULT_GLOBAL_HOTKEY_SETTINGS.target,
  };
}

function ensureTraySettings(value: unknown): TraySettings {
  if (typeof value !== "object" || value === null) return { ...DEFAULT_TRAY_SETTINGS };
  const raw = value as Partial<TraySettings>;
  const enabled = raw.enabled === true;
  return {
    enabled,
    close_to_tray: enabled && raw.close_to_tray === true,
  };
}
