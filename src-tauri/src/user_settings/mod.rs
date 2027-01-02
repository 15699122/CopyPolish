// user_settings/mod.rs
// =============================================================================
// 用户设置持久化（ADR：docs/decisions/settings-storage-policy.md 方案 B）。
// 默认保存在「可执行文件所在目录」下的 rules.yaml（YAML 格式）；
// exe 目录不可写时，启动时一次性决策回退到平台应用数据目录
// （Windows %APPDATA%\CopyPolish、Linux/macOS ~/.config/CopyPolish），
// 并通过 UsingAppDataFallback 提醒前端展示实际生效路径。
//
// 迁移：若 rules.yaml 不存在但同目录存在旧版 ccw-formatter-settings.json，
// 自动读取旧 JSON 并转换写入新的 rules.yaml。
//
// 注意：单元测试一律使用系统临时目录中的随机文件，绝不写仓库内文件，
// 避免测试之间 / 测试与真实设置之间的写覆盖。
// =============================================================================

pub mod desktop;
pub mod model;
pub mod presets;
pub mod storage;
pub mod validation;

#[cfg(feature = "desktop")]
#[allow(unused_imports)]
pub use desktop::{validate_global_hotkey_binding, DEFAULT_CLIPBOARD_TARGET};
#[allow(unused_imports)]
pub use desktop::{GlobalHotkeySettings, TraySettings, MAX_CLIPBOARD_TARGET_BYTES};
#[allow(unused_imports)]
pub use model::{
    default_shortcut_bindings, EditorFontSize, FontFamily, LayoutMode, LoadedUserSettings,
    OutputMode, SettingsLoadNotice, ShortcutSettings, ThemeMode, UiScale, UserSettings,
    LEGACY_SETTINGS_FILE_NAME, MAX_SETTINGS_FILE_BYTES, MAX_SHORTCUT_BINDING_BYTES,
    SETTINGS_BACKUP_FILE_NAME, SETTINGS_FILE_NAME,
};
#[cfg(any(feature = "desktop", test))]
#[allow(unused_imports)]
pub use presets::validate_preset_name_with_existing;
#[cfg(feature = "desktop")]
#[allow(unused_imports)]
pub use presets::{
    export_user_presets_json, import_user_presets_json, PresetBundleError, PresetImportResult,
};
#[cfg(test)]
#[allow(unused_imports)]
pub use presets::{validate_preset_name, MAX_USER_PRESETS, MAX_USER_PRESET_NAME_CHARS};
#[allow(unused_imports)]
pub use presets::{UserPreset, MAX_USER_PRESETS_HARD, MAX_USER_PRESET_NAME_BYTES};
#[cfg(test)]
#[allow(unused_imports)]
pub use storage::load_from_dir;
#[allow(unused_imports)]
pub(crate) use storage::{backup_path_for, dir_is_writable};
#[cfg(test)]
use storage::{dir_has_any_settings, resolve_storage_dir, temporary_path_for};
#[allow(unused_imports)]
pub use storage::{
    load_from, load_from_dir_with_status, load_from_with_notices, load_strict_from_path,
    load_with_status, save, save_to, settings_dir, settings_path, uses_app_data_fallback,
};
#[allow(unused_imports)]
pub(crate) use validation::validate_replacements_hard;
#[allow(unused_imports)]
pub use validation::{enforce_input_privacy, sanitize_user_settings, validate_user_settings};

#[cfg(test)]
use crate::engine::{
    CharacterConversion, ReplacementPair, MAX_REPLACEMENTS, MAX_REPLACEMENT_FIELD_BYTES,
};
#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::path::PathBuf;

#[cfg(test)]
mod tests;
