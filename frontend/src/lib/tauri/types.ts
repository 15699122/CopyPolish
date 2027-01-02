/**
 * Tauri IPC 领域类型、错误分类、默认值常量与读取归一化辅助函数。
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

export type CharacterConversion =
  | "none"
  | "t2s"
  | "s2t"
  | "s2tw"
  | "tw2s"
  | "s2twp"
  | "tw2sp"
  | "s2hk"
  | "hk2s";

export interface UserPreset {
  name: string;
  enabled: string[];
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
}

export interface PresetImportResult {
  presets: UserPreset[];
  importedNames: string[];
  skippedConflicts: string[];
  droppedUnknownRules: number;
}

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
  | "file_too_large"
  | "file_invalid_utf8"
  | "file_path_unsafe"
  | "file_io_failed"
  | "settings_too_large"
  | "settings_invalid"
  | "settings_permission_denied"
  | "settings_path_unsafe"
  | "internal";

export interface CommandError {
  code: CommandErrorCode;
  message: string;
}

export const SAFE_COMMAND_ERROR_MESSAGES: Record<CommandErrorCode, string> = {
  input_too_large: "输入文本超过允许大小（10 MiB）。",
  too_many_rules: "启用的规则数量超过允许上限。",
  too_many_replacements: "自定义替换项数量超过允许上限。",
  replacement_too_large: "自定义替换项字段超过允许大小。",
  invalid_regex: "正则替换无效，请检查语法与捕获组引用。",
  regex_too_complex: "正则替换过于复杂，超出允许的编译大小限制。",
  too_many_regex_replacements: "正则替换项数量超过允许上限（32 条）。",
  invalid_preset_name: "预设名称无效。",
  invalid_preset_import: "预设 JSON 导入失败，请检查格式后重试。",
  file_too_large: "文件超过允许大小（2 MiB）。",
  file_invalid_utf8: "文件不是有效的 UTF-8 纯文本，已拒绝导入。",
  file_path_unsafe: "目标路径不安全（符号链接或非普通文件），已拒绝读写。",
  file_io_failed: "文件读写失败，请检查权限或路径后重试。",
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

export type RuleSelection =
  | { mode: "all" }
  | { mode: "defaults" }
  | { mode: "only"; keys: string[] }
  | { mode: "none" };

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

export interface ImportTextFileResult {
  cancelled: boolean;
  content: string | null;
  fileName: string | null;
}

export interface ExportTextFileResult {
  cancelled: boolean;
  fileName: string | null;
}

/** 主窗口拖拽悬停态事件载荷（仅布尔态，绝不含文件路径）。 */
export interface FileDragHoverPayload {
  dragging: boolean;
}

/** 主窗口原生文件拖放结果事件载荷（成功仅含基名与文本，失败含安全错误码与提示）。 */
export interface FileDropResultPayload {
  ok: boolean;
  content: string | null;
  fileName: string | null;
  errorCode: CommandErrorCode | null;
  errorMessage: string | null;
}

export type ThemeMode = "system" | "light" | "dark";
export type FontFamily =
  | "system"
  | "microsoft-yahei"
  | "pingfang"
  | "noto-sans-cjk"
  | "simsun"
  | "simhei";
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

/** 托盘切换预设后向前端广播的轻量配置快照（绝不含用户正文）。 */
export interface TraySyncedSettings {
  enabled: string[];
  replacements: ReplacementPair[];
  conversion: CharacterConversion;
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

export interface LoadedUserSettings extends UserSettings {
  notices: SettingsLoadNotice[];
}

export function ensureRestoreLastInput(value: unknown): boolean {
  return value === true;
}

export function ensureShortcutSettings(value: unknown): ShortcutSettings {
  const fallback = DEFAULT_SHORTCUT_SETTINGS;
  if (typeof value !== "object" || value === null) return fallback;
  const raw = value as Partial<ShortcutSettings>;
  const bindings =
    typeof raw.bindings === "object" && raw.bindings !== null
      ? { ...fallback.bindings, ...(raw.bindings as ShortcutBindings) }
      : { ...fallback.bindings };
  return { enabled: raw.enabled ?? true, bindings };
}

export function ensureThemeMode(value: unknown): ThemeMode {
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

export function ensureEditorFontSize(value: unknown): EditorFontSize {
  if (value === "small" || value === "large" || value === "x-large") return value;
  return "normal";
}

export function ensureUiScale(value: unknown): UiScale {
  if (value === "compact" || value === "small" || value === "large" || value === "x-large") {
    return value;
  }
  return "normal";
}

export function ensureOutputMode(value: unknown): OutputMode {
  return value === "manual" ? "manual" : "realtime";
}

export function ensureLayoutMode(value: unknown): LayoutMode {
  if (value === "horizontal" || value === "vertical") return value;
  return "auto";
}

export function ensureCharacterConversion(value: unknown): CharacterConversion {
  if (
    value === "t2s" ||
    value === "s2t" ||
    value === "s2tw" ||
    value === "tw2s" ||
    value === "s2twp" ||
    value === "tw2sp" ||
    value === "s2hk" ||
    value === "hk2s"
  ) {
    return value;
  }
  return "none";
}

export function ensureReplacements(value: unknown): ReplacementPair[] {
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

export function ensureUserPresets(value: unknown): UserPreset[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter(
      (item): item is Partial<UserPreset> =>
        typeof item === "object" &&
        item !== null &&
        typeof item.name === "string" &&
        item.name.trim().length > 0,
    )
    .map((item) => ({
      name: item.name!.trim(),
      enabled: Array.isArray(item.enabled)
        ? item.enabled.filter((k): k is string => typeof k === "string")
        : [],
      replacements: ensureReplacements(item.replacements),
      conversion: ensureCharacterConversion(item.conversion),
    }));
}

export function ensureGlobalHotkeySettings(value: unknown): GlobalHotkeySettings {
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

export function ensureTraySettings(value: unknown): TraySettings {
  if (typeof value !== "object" || value === null) return { ...DEFAULT_TRAY_SETTINGS };
  const raw = value as Partial<TraySettings>;
  const enabled = raw.enabled === true;
  return {
    enabled,
    close_to_tray: enabled && raw.close_to_tray === true,
  };
}
