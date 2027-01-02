// user_settings/validation.rs
// =============================================================================
// 用户设置隐私归一化、软修复与硬资源上限校验。
// =============================================================================

use super::desktop::{self, MAX_CLIPBOARD_TARGET_BYTES};
use super::model::{SettingsLoadNotice, UserSettings, MAX_SHORTCUT_BINDING_BYTES};
use super::presets::{self, MAX_USER_PRESETS_HARD, MAX_USER_PRESET_NAME_BYTES};
use crate::engine::{
    ReplacementPair, MAX_REGEX_PATTERN_BYTES, MAX_REGEX_REPLACEMENTS, MAX_REPLACEMENTS,
    MAX_REPLACEMENT_FIELD_BYTES, MAX_RULE_SELECTION_KEYS,
};

/// 按隐私开关归一化设置中的用户正文：未开启恢复时清空 `last_input`。
///
/// 所有持久化入口（GUI command、TUI persist）在写入前必须调用，
/// 保证正文不会在用户未显式开启“恢复上次输入”时进入设置文件。
pub fn enforce_input_privacy(settings: &mut UserSettings) {
    if !settings.restore_last_input {
        settings.last_input = String::new();
    }
}

/// 对设置执行软归一化（不判整文件损坏）：
/// 1. 按隐私开关清空 `last_input`（调用 `enforce_input_privacy`）；
/// 2. 清理/去重/截断非法 `user_presets`，并返回对应 notice。
pub fn sanitize_user_settings(settings: &mut UserSettings) -> Vec<SettingsLoadNotice> {
    enforce_input_privacy(settings);
    let mut notices = Vec::new();
    if presets::sanitize_user_presets(&mut settings.user_presets) {
        notices.push(SettingsLoadNotice::UserPresetsSanitized);
    }
    if desktop::sanitize_desktop_settings(settings) {
        notices.push(SettingsLoadNotice::DesktopSettingsSanitized);
    }
    notices
}

pub(crate) fn validate_replacements_hard(replacements: &[ReplacementPair]) -> Result<(), String> {
    if replacements.len() > MAX_REPLACEMENTS {
        return Err(format!(
            "replacements exceed the {} item limit",
            MAX_REPLACEMENTS
        ));
    }
    let mut regex_count = 0usize;
    for pair in replacements {
        if pair.from.len() > MAX_REPLACEMENT_FIELD_BYTES
            || pair.to.len() > MAX_REPLACEMENT_FIELD_BYTES
        {
            return Err(format!(
                "replacement fields exceed the {} KiB limit",
                MAX_REPLACEMENT_FIELD_BYTES / 1024
            ));
        }
        if pair.is_regex {
            regex_count += 1;
            if regex_count > MAX_REGEX_REPLACEMENTS {
                return Err(format!(
                    "regex replacements exceed the {} item limit",
                    MAX_REGEX_REPLACEMENTS
                ));
            }
            if pair.from.len() > MAX_REGEX_PATTERN_BYTES {
                return Err(format!(
                    "regex replacement pattern exceeds the {} KiB limit",
                    MAX_REGEX_PATTERN_BYTES / 1024
                ));
            }
        }
    }
    Ok(())
}

/// 校验用户设置资源规模。保存入口和文件序列化入口都应调用，避免
/// 恶意/损坏调用方通过设置文件制造无界的内存或磁盘增长。
///
/// 注意：此处**不编译正则**，确保用户编辑中的非法正则不会导致整个
/// `rules.yaml` 在启动时被判定为损坏。
pub fn validate_user_settings(settings: &UserSettings) -> Result<(), String> {
    if settings.enabled.len() > MAX_RULE_SELECTION_KEYS {
        return Err(format!(
            "enabled rules exceed the {} key limit",
            MAX_RULE_SELECTION_KEYS
        ));
    }
    validate_replacements_hard(&settings.replacements)?;
    if settings.user_presets.len() > MAX_USER_PRESETS_HARD {
        return Err(format!(
            "user presets exceed the {} item limit",
            MAX_USER_PRESETS_HARD
        ));
    }
    for preset in &settings.user_presets {
        if preset.name.len() > MAX_USER_PRESET_NAME_BYTES {
            return Err(format!(
                "user preset name exceeds the {} byte limit",
                MAX_USER_PRESET_NAME_BYTES
            ));
        }
        if preset.enabled.len() > MAX_RULE_SELECTION_KEYS {
            return Err(format!(
                "user preset enabled rules exceed the {} key limit",
                MAX_RULE_SELECTION_KEYS
            ));
        }
        validate_replacements_hard(&preset.replacements)?;
    }
    for binding in settings.shortcuts.bindings.values() {
        if binding.len() > MAX_SHORTCUT_BINDING_BYTES {
            return Err(format!(
                "shortcut bindings exceed the {} byte limit",
                MAX_SHORTCUT_BINDING_BYTES
            ));
        }
    }
    if settings.global_hotkey.binding.len() > MAX_SHORTCUT_BINDING_BYTES {
        return Err(format!(
            "global hotkey binding exceeds the {} byte limit",
            MAX_SHORTCUT_BINDING_BYTES
        ));
    }
    if settings.global_hotkey.target.len() > MAX_CLIPBOARD_TARGET_BYTES {
        return Err(format!(
            "global hotkey target exceeds the {} byte limit",
            MAX_CLIPBOARD_TARGET_BYTES
        ));
    }
    Ok(())
}
