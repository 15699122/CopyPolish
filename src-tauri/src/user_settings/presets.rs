//! 自定义预设（UserPreset）数据模型、名称校验与软归一化。

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::engine::{
    self, presets as builtin_presets, CharacterConversion, Preset, ReplacementPair, RuleMeta,
    RuleSelection,
};

pub const MAX_USER_PRESETS: usize = 20;
pub const MAX_USER_PRESETS_HARD: usize = 100;
pub const MAX_USER_PRESET_NAME_CHARS: usize = 32;
pub const MAX_USER_PRESET_NAME_BYTES: usize = 256;
pub const USER_PRESET_KEY_PREFIX: &str = "user:";

/// 用户自定义预设（存储在 `rules.yaml` 的 `user_presets` 字段）。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct UserPreset {
    pub name: String,
    /// 启用规则 key 快照（与顶层 `enabled` 同构）。
    #[serde(default)]
    pub enabled: Vec<String>,
    #[serde(default)]
    pub replacements: Vec<ReplacementPair>,
    #[serde(default)]
    pub conversion: CharacterConversion,
}

impl UserPreset {
    /// 转换为统一请求模型 `Preset`（内部 key 使用 `user:<name>`）。
    /// 由 TUI / CLI 二进制调用；lib crate 目标下未直接引用。
    #[allow(dead_code)]
    pub fn to_preset(&self, rules: &[RuleMeta]) -> Preset {
        let valid_keys: Vec<String> = self
            .enabled
            .iter()
            .filter(|key| rules.iter().any(|rule| &rule.key == *key))
            .cloned()
            .collect();
        Preset {
            key: format!("{USER_PRESET_KEY_PREFIX}{}", self.name),
            name: self.name.clone(),
            description: format!("自定义预设（{} 条规则）", valid_keys.len()),
            selection: RuleSelection::Only { keys: valid_keys },
            replacements: self.replacements.clone(),
            conversion: self.conversion,
        }
    }
}

fn is_control_or_newline(ch: char) -> bool {
    ch.is_control() || ch == '\n' || ch == '\r'
}

fn conflicts_with_builtin(name: &str) -> bool {
    builtin_presets().iter().any(|preset| {
        preset.key.eq_ignore_ascii_case(name) || preset.name.eq_ignore_ascii_case(name)
    })
}

/// 校验自定义预设名称（不含重名检查），成功返回 `trim` 后的规范化名称。
pub fn validate_preset_name(raw_name: &str) -> Result<String, String> {
    let name = raw_name.trim();
    if name.is_empty() {
        return Err("预设名称不能为空。".to_string());
    }
    let char_count = name.chars().count();
    if char_count > MAX_USER_PRESET_NAME_CHARS {
        return Err(format!(
            "预设名称不能超过 {MAX_USER_PRESET_NAME_CHARS} 个字符。"
        ));
    }
    if name.len() > MAX_USER_PRESET_NAME_BYTES {
        return Err("预设名称过长。".to_string());
    }
    if name.chars().any(is_control_or_newline) {
        return Err("预设名称不能包含控制字符或换行符。".to_string());
    }
    if name
        .to_ascii_lowercase()
        .starts_with(USER_PRESET_KEY_PREFIX)
    {
        return Err("预设名称不能以 \"user:\" 开头。".to_string());
    }
    if conflicts_with_builtin(name) {
        return Err("预设名称不能与内置预设名称或标识冲突。".to_string());
    }
    Ok(name.to_string())
}

/// 校验自定义预设名称并检查是否与已有名称重名（ASCII 大小写不敏感）。
pub fn validate_preset_name_with_existing(
    raw_name: &str,
    existing_names: &[String],
) -> Result<String, String> {
    let name = validate_preset_name(raw_name)?;
    if existing_names
        .iter()
        .any(|existing| existing.trim().eq_ignore_ascii_case(&name))
    {
        return Err("已存在同名自定义预设。".to_string());
    }
    Ok(name)
}

/// 软归一化 `user_presets`：剔除非法/冲突/重名项、截断至软上限、迁移预设内规则 key。
/// 返回 `true` 表示发生了修复或丢弃（调用方应产生 `SettingsLoadNotice::UserPresetsSanitized`）。
pub fn sanitize_user_presets(presets: &mut Vec<UserPreset>) -> bool {
    let mut changed = false;
    let mut seen: HashSet<String> = HashSet::new();
    let mut kept = Vec::with_capacity(presets.len().min(MAX_USER_PRESETS));

    for mut preset in std::mem::take(presets) {
        let Ok(normalized_name) = validate_preset_name(&preset.name) else {
            changed = true;
            continue;
        };
        if normalized_name != preset.name {
            preset.name = normalized_name.clone();
            changed = true;
        }
        let fold_key = normalized_name.to_ascii_lowercase();
        if !seen.insert(fold_key) {
            changed = true;
            continue;
        }
        if kept.len() >= MAX_USER_PRESETS {
            changed = true;
            continue;
        }
        let normalized_enabled = engine::normalize_rule_keys(&preset.enabled);
        if normalized_enabled != preset.enabled {
            preset.enabled = normalized_enabled;
            changed = true;
        }
        kept.push(preset);
    }

    *presets = kept;
    changed
}
