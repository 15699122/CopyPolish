//! 桌面端扩展设置（全局热键与系统托盘）及软归一化校验。

use serde::{Deserialize, Serialize};

use super::presets::{MAX_USER_PRESET_NAME_BYTES, USER_PRESET_KEY_PREFIX};
use super::UserSettings;
use crate::engine;

/// 默认全局剪贴板排版热键（三修饰键 + F，避免抢占常用应用快捷键）。
pub const DEFAULT_GLOBAL_HOTKEY_BINDING: &str = "CtrlOrCmd+Alt+Shift+KeyF";
/// 默认剪贴板排版目标配置：使用当前主界面规则配置。
pub const DEFAULT_CLIPBOARD_TARGET: &str = "current";
/// 目标配置字段最大字节数（覆盖 `user:<name>` 前缀与名称上限）。
pub const MAX_CLIPBOARD_TARGET_BYTES: usize = MAX_USER_PRESET_NAME_BYTES + 16;

fn default_global_hotkey_binding() -> String {
    DEFAULT_GLOBAL_HOTKEY_BINDING.to_string()
}

fn default_clipboard_target() -> String {
    DEFAULT_CLIPBOARD_TARGET.to_string()
}

/// 显式全局剪贴板排版热键设置（默认关闭，纯 opt-in）。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GlobalHotkeySettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_global_hotkey_binding")]
    pub binding: String,
    #[serde(default = "default_clipboard_target")]
    pub target: String,
}

impl Default for GlobalHotkeySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            binding: default_global_hotkey_binding(),
            target: default_clipboard_target(),
        }
    }
}

impl GlobalHotkeySettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// 系统托盘与关闭行为设置（默认全部关闭，纯 opt-in）。
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct TraySettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub close_to_tray: bool,
}

impl TraySettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// 是否为允许用于全局热键的主键 code。
pub fn is_allowed_global_hotkey_code(code: &str) -> bool {
    if let Some(rest) = code.strip_prefix("Key") {
        return rest.len() == 1 && rest.bytes().all(|b| b.is_ascii_uppercase());
    }
    if let Some(rest) = code.strip_prefix("Digit") {
        return rest.len() == 1 && rest.bytes().all(|b| b.is_ascii_digit());
    }
    if let Some(rest) = code.strip_prefix('F') {
        if let Ok(num) = rest.parse::<u8>() {
            return (1..=12).contains(&num) && num.to_string() == rest;
        }
    }
    false
}

/// 规范化并校验全局热键组合键字符串（格式：`CtrlOrCmd+Alt+Shift+KeyF`）。
///
/// 安全约束：
/// - 必须包含 `CtrlOrCmd`，且至少包含 2 个修饰键（防止劫持 `Ctrl+C/V/S`）；
/// - 主键仅允许 `KeyA`–`KeyZ`、`Digit0`–`Digit9`、`F1`–`F12`；
/// - 拒绝高危系统快捷键（如 `CtrlOrCmd+Alt+Delete`、`Alt+F4`、`CtrlOrCmd+Shift+Escape`、
///   `CtrlOrCmd+KeyW/Q/T/N`）。
pub fn validate_global_hotkey_binding(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("全局热键不能为空。".to_string());
    }
    let parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
    if parts.len() < 3 {
        return Err("全局热键必须包含 CtrlOrCmd 及至少两个修饰键。".to_string());
    }
    let key = *parts.last().unwrap_or(&"");
    let mods = &parts[..parts.len() - 1];

    let mut has_ctrl_or_cmd = false;
    let mut has_alt = false;
    let mut has_shift = false;
    for m in mods {
        match *m {
            "CtrlOrCmd" if !has_ctrl_or_cmd => has_ctrl_or_cmd = true,
            "Alt" if !has_alt => has_alt = true,
            "Shift" if !has_shift => has_shift = true,
            _ => {
                return Err(format!("不支持的修饰键或重复修饰键：{m}"));
            }
        }
    }

    let mod_count = usize::from(has_ctrl_or_cmd) + usize::from(has_alt) + usize::from(has_shift);
    if !has_ctrl_or_cmd || mod_count < 2 {
        return Err("全局热键必须包含 CtrlOrCmd 及至少两个修饰键。".to_string());
    }

    if matches!(
        (has_ctrl_or_cmd, has_alt, has_shift, key),
        (true, true, false, "Delete")
            | (false, true, false, "F4")
            | (true, false, true, "Escape")
            | (true, false, false, "KeyW" | "KeyQ" | "KeyT" | "KeyN")
    ) {
        return Err("不能使用系统保留的高危快捷键作为全局热键。".to_string());
    }

    if !is_allowed_global_hotkey_code(key) {
        return Err("全局热键主键仅支持字母（A–Z）、数字（0–9）或功能键（F1–F12）。".to_string());
    }

    let mut normalized = Vec::with_capacity(4);
    if has_ctrl_or_cmd {
        normalized.push("CtrlOrCmd");
    }
    if has_alt {
        normalized.push("Alt");
    }
    if has_shift {
        normalized.push("Shift");
    }
    normalized.push(key);
    Ok(normalized.join("+"))
}

/// 检查剪贴板排版目标是否有效（`current`、内置预设 key 或已存在的 `user:<name>`）。
pub fn is_valid_clipboard_target(target: &str, settings: &UserSettings) -> bool {
    if target == DEFAULT_CLIPBOARD_TARGET {
        return true;
    }
    if engine::presets().iter().any(|p| p.key == target) {
        return true;
    }
    if let Some(name) = target.strip_prefix(USER_PRESET_KEY_PREFIX) {
        return settings.user_presets.iter().any(|p| p.name == name);
    }
    false
}

/// 对桌面端设置执行软归一化（不判整文件损坏）。
/// 若有任何字段被修正，返回 `true` 以便调用方追加 `SettingsLoadNotice::DesktopSettingsSanitized`。
pub fn sanitize_desktop_settings(settings: &mut UserSettings) -> bool {
    let mut changed = false;

    match validate_global_hotkey_binding(&settings.global_hotkey.binding) {
        Ok(normalized) => {
            if settings.global_hotkey.binding != normalized {
                settings.global_hotkey.binding = normalized;
                changed = true;
            }
        }
        Err(_) => {
            settings.global_hotkey.binding = default_global_hotkey_binding();
            if settings.global_hotkey.enabled {
                settings.global_hotkey.enabled = false;
            }
            changed = true;
        }
    }

    if !is_valid_clipboard_target(&settings.global_hotkey.target, settings) {
        settings.global_hotkey.target = default_clipboard_target();
        changed = true;
    }

    if settings.tray.close_to_tray && !settings.tray.enabled {
        settings.tray.close_to_tray = false;
        changed = true;
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_settings::{SettingsLoadNotice, UserPreset};

    #[test]
    fn defaults_are_opt_in_and_omitted_from_yaml() {
        let settings = UserSettings::default();
        assert!(!settings.global_hotkey.enabled);
        assert_eq!(
            settings.global_hotkey.binding,
            DEFAULT_GLOBAL_HOTKEY_BINDING
        );
        assert_eq!(settings.global_hotkey.target, DEFAULT_CLIPBOARD_TARGET);
        assert!(!settings.tray.enabled);
        assert!(!settings.tray.close_to_tray);

        let yaml = serde_yaml::to_string(&settings).expect("serialize settings");
        assert!(!yaml.contains("global_hotkey"));
        assert!(!yaml.contains("tray:"));
    }

    #[test]
    fn legacy_yaml_without_desktop_fields_deserializes_to_defaults() {
        let yaml = "enabled: []\n";
        let settings: UserSettings = serde_yaml::from_str(yaml).expect("deserialize legacy yaml");
        assert_eq!(settings.global_hotkey, GlobalHotkeySettings::default());
        assert_eq!(settings.tray, TraySettings::default());
    }

    #[test]
    fn binding_validation_enforces_modifiers_keys_and_blacklist() {
        assert_eq!(
            validate_global_hotkey_binding("Shift+CtrlOrCmd+Alt+KeyF").unwrap(),
            "CtrlOrCmd+Alt+Shift+KeyF"
        );
        assert_eq!(
            validate_global_hotkey_binding("CtrlOrCmd+Shift+Digit1").unwrap(),
            "CtrlOrCmd+Shift+Digit1"
        );
        assert_eq!(
            validate_global_hotkey_binding("CtrlOrCmd+Alt+F9").unwrap(),
            "CtrlOrCmd+Alt+F9"
        );
        assert!(validate_global_hotkey_binding("CtrlOrCmd+KeyC").is_err());
        assert!(validate_global_hotkey_binding("Alt+F4").is_err());
        assert!(validate_global_hotkey_binding("CtrlOrCmd+Shift+Escape").is_err());
        assert!(validate_global_hotkey_binding("CtrlOrCmd+Alt+Delete").is_err());
        assert!(validate_global_hotkey_binding("CtrlOrCmd+Alt+Space").is_err());
        assert!(validate_global_hotkey_binding("CtrlOrCmd+Alt+F13").is_err());
        assert!(validate_global_hotkey_binding("Alt+Shift+KeyF").is_err());
    }

    #[test]
    fn sanitize_resets_invalid_desktop_settings_with_notice() {
        let mut settings = UserSettings {
            global_hotkey: GlobalHotkeySettings {
                enabled: true,
                binding: "CtrlOrCmd+KeyC".to_string(),
                target: "user:missing".to_string(),
            },
            tray: TraySettings {
                enabled: false,
                close_to_tray: true,
            },
            ..UserSettings::default()
        };

        let notices = crate::user_settings::sanitize_user_settings(&mut settings);
        assert!(notices.contains(&SettingsLoadNotice::DesktopSettingsSanitized));
        assert!(!settings.global_hotkey.enabled);
        assert_eq!(
            settings.global_hotkey.binding,
            DEFAULT_GLOBAL_HOTKEY_BINDING
        );
        assert_eq!(settings.global_hotkey.target, DEFAULT_CLIPBOARD_TARGET);
        assert!(!settings.tray.close_to_tray);
    }

    #[test]
    fn sanitize_keeps_valid_builtin_and_user_preset_targets() {
        let mut settings = UserSettings {
            user_presets: vec![UserPreset {
                name: "我的预设".to_string(),
                enabled: vec![],
                replacements: vec![],
                conversion: Default::default(),
            }],
            global_hotkey: GlobalHotkeySettings {
                enabled: true,
                binding: DEFAULT_GLOBAL_HOTKEY_BINDING.to_string(),
                target: "user:我的预设".to_string(),
            },
            tray: TraySettings {
                enabled: true,
                close_to_tray: true,
            },
            ..UserSettings::default()
        };

        let notices = crate::user_settings::sanitize_user_settings(&mut settings);
        assert!(!notices.contains(&SettingsLoadNotice::DesktopSettingsSanitized));
        assert_eq!(settings.global_hotkey.target, "user:我的预设");
        assert!(settings.tray.close_to_tray);

        settings.global_hotkey.target = "pdf-cleaning".to_string();
        assert!(!sanitize_desktop_settings(&mut settings));
    }
}
