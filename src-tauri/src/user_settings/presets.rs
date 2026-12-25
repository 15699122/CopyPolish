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
#[cfg(any(feature = "desktop", test))]
pub const PRESET_BUNDLE_VERSION: u32 = 1;
#[cfg(any(feature = "desktop", test))]
pub const MAX_PRESET_IMPORT_BYTES: usize = 512 * 1024;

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
#[cfg(any(feature = "desktop", test))]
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

/// 版本化的自定义预设 JSON 导出/导入载荷（仅含预设定义，不含正文或个人配置）。
#[cfg(any(feature = "desktop", test))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct UserPresetBundle {
    pub version: u32,
    pub presets: Vec<UserPreset>,
}

/// 预设 JSON 导入结果：返回合并后的完整预设列表、新导入项与跳过的重名项。
#[cfg(any(feature = "desktop", test))]
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetImportResult {
    pub presets: Vec<UserPreset>,
    pub imported_names: Vec<String>,
    pub skipped_conflicts: Vec<String>,
    pub dropped_unknown_rules: usize,
}

/// 预设 JSON 导出/导入的分类错误，供 command 层映射为安全错误码与提示。
#[cfg(any(feature = "desktop", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresetBundleError {
    TooLarge(String),
    InvalidJson(String),
    InvalidRegex(String),
    InvalidPreset(String),
    LimitExceeded(String),
}

/// 将指定自定义预设序列化为带版本号的 JSON（绝不包含 `last_input` 或其他个人设置）。
#[cfg(any(feature = "desktop", test))]
pub fn export_user_presets_json(presets: &[UserPreset]) -> Result<String, PresetBundleError> {
    if presets.len() > MAX_USER_PRESETS {
        return Err(PresetBundleError::LimitExceeded(format!(
            "单次最多导出 {MAX_USER_PRESETS} 条自定义预设。"
        )));
    }
    let mut normalized = Vec::with_capacity(presets.len());
    for preset in presets {
        let name = validate_preset_name(&preset.name).map_err(PresetBundleError::InvalidPreset)?;
        super::validate_replacements_hard(&preset.replacements).map_err(|_| {
            PresetBundleError::LimitExceeded("预设中的替换项超出允许上限。".to_string())
        })?;
        normalized.push(UserPreset {
            name,
            enabled: engine::normalize_rule_keys(&preset.enabled),
            replacements: preset.replacements.clone(),
            conversion: normalize_conversion_for_build(preset.conversion),
        });
    }
    let bundle = UserPresetBundle {
        version: PRESET_BUNDLE_VERSION,
        presets: normalized,
    };
    serde_json::to_string_pretty(&bundle)
        .map_err(|_| PresetBundleError::InvalidJson("导出预设 JSON 序列化失败。".to_string()))
}

#[cfg(any(feature = "desktop", test))]
fn normalize_conversion_for_build(conversion: CharacterConversion) -> CharacterConversion {
    #[cfg(feature = "simplified-trad-conversion")]
    {
        conversion
    }
    #[cfg(not(feature = "simplified-trad-conversion"))]
    {
        let _ = conversion;
        CharacterConversion::None
    }
}

/// 解析并校验自定义预设 JSON 载荷，与现有列表安全合并：
/// - 校验大小上限、JSON 结构、版本号（仅支持 version=1）；
/// - 校验预设名称、规则 key 归一化（剔除未知 key）、替换数量与正则安全性；
/// - 重名（与现有预设或同批次内重复，ASCII 大小写不敏感）一律跳过并记录在 `skipped_conflicts`，绝不静默覆盖；
/// - 校验合并后总数不超过 `MAX_USER_PRESETS`（20）。
#[cfg(any(feature = "desktop", test))]
pub fn import_user_presets_json(
    raw_json: &str,
    existing: &[UserPreset],
) -> Result<PresetImportResult, PresetBundleError> {
    if raw_json.len() > MAX_PRESET_IMPORT_BYTES {
        return Err(PresetBundleError::TooLarge(format!(
            "导入的预设 JSON 超过大小上限（{} KiB）。",
            MAX_PRESET_IMPORT_BYTES / 1024
        )));
    }
    let trimmed = raw_json.trim();
    if trimmed.is_empty() {
        return Err(PresetBundleError::InvalidJson(
            "请输入要导入的预设 JSON 内容。".to_string(),
        ));
    }

    let bundle: UserPresetBundle = serde_json::from_str(trimmed).map_err(|_| {
        PresetBundleError::InvalidJson(
            "预设 JSON 格式无效，请确认包含 version 与 presets 字段。".to_string(),
        )
    })?;

    if bundle.version != PRESET_BUNDLE_VERSION {
        return Err(PresetBundleError::InvalidJson(format!(
            "不支持的预设格式版本（仅支持 version = {PRESET_BUNDLE_VERSION}）。"
        )));
    }
    if bundle.presets.is_empty() {
        return Err(PresetBundleError::InvalidPreset(
            "导入 JSON 中不包含任何预设。".to_string(),
        ));
    }
    if bundle.presets.len() > MAX_USER_PRESETS_HARD {
        return Err(PresetBundleError::LimitExceeded(format!(
            "单次导入的预设数量超过允许上限（{MAX_USER_PRESETS_HARD} 条）。"
        )));
    }

    let mut seen: HashSet<String> = existing
        .iter()
        .map(|preset| preset.name.trim().to_ascii_lowercase())
        .collect();
    let mut merged = existing.to_vec();
    let mut imported_names = Vec::new();
    let mut skipped_conflicts = Vec::new();
    let mut dropped_unknown_rules = 0usize;

    for (idx, preset) in bundle.presets.into_iter().enumerate() {
        let ordinal = idx + 1;
        let normalized_name = validate_preset_name(&preset.name).map_err(|msg| {
            PresetBundleError::InvalidPreset(format!("第 {ordinal} 条预设名称无效：{msg}"))
        })?;

        if preset.enabled.len() > engine::MAX_RULE_SELECTION_KEYS {
            return Err(PresetBundleError::LimitExceeded(format!(
                "第 {ordinal} 条预设启用的规则数量超过允许上限。"
            )));
        }

        super::validate_replacements_hard(&preset.replacements).map_err(|_| {
            PresetBundleError::LimitExceeded(format!(
                "第 {ordinal} 条预设的自定义替换项超出允许上限。"
            ))
        })?;

        let regex_issues = engine::validate_replacements(&preset.replacements);
        if let Some(first_issue) = regex_issues.first() {
            return Err(PresetBundleError::InvalidRegex(format!(
                "第 {ordinal} 条预设包含无效正则替换：{}",
                first_issue.message
            )));
        }

        let fold_key = normalized_name.to_ascii_lowercase();
        if !seen.insert(fold_key) {
            skipped_conflicts.push(normalized_name);
            continue;
        }

        if merged.len() >= MAX_USER_PRESETS {
            return Err(PresetBundleError::LimitExceeded(format!(
                "导入后自定义预设总数将超过上限（{MAX_USER_PRESETS} 条）。"
            )));
        }

        let raw_enabled_count = preset.enabled.len();
        let normalized_enabled = engine::normalize_rule_keys(&preset.enabled);
        dropped_unknown_rules += raw_enabled_count.saturating_sub(normalized_enabled.len());

        merged.push(UserPreset {
            name: normalized_name.clone(),
            enabled: normalized_enabled,
            replacements: preset.replacements,
            conversion: normalize_conversion_for_build(preset.conversion),
        });
        imported_names.push(normalized_name);
    }

    Ok(PresetImportResult {
        presets: merged,
        imported_names,
        skipped_conflicts,
        dropped_unknown_rules,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_preset(name: &str) -> UserPreset {
        UserPreset {
            name: name.to_string(),
            enabled: vec!["spacing.cjk-latin".to_string()],
            replacements: vec![ReplacementPair {
                from: "foo".to_string(),
                to: "bar".to_string(),
                active: true,
                is_regex: false,
            }],
            conversion: CharacterConversion::None,
        }
    }

    #[test]
    fn preset_bundle_json_roundtrip_and_no_personal_fields() {
        let exported =
            export_user_presets_json(&[sample_preset("公众号排版")]).expect("export succeeds");
        let parsed: serde_json::Value = serde_json::from_str(&exported).expect("valid json");
        assert_eq!(parsed["version"], PRESET_BUNDLE_VERSION);
        assert!(parsed.get("last_input").is_none());
        assert!(parsed.get("shortcuts").is_none());

        let result = import_user_presets_json(&exported, &[]).expect("import succeeds");
        assert_eq!(result.imported_names, vec!["公众号排版".to_string()]);
        assert!(result.skipped_conflicts.is_empty());
        assert_eq!(result.dropped_unknown_rules, 0);
        assert_eq!(result.presets.len(), 1);
        assert_eq!(result.presets[0].name, "公众号排版");
    }

    #[test]
    fn import_rejects_invalid_json_and_unsupported_version() {
        let err = import_user_presets_json("{not json", &[]).unwrap_err();
        assert!(matches!(err, PresetBundleError::InvalidJson(_)));

        let err = import_user_presets_json(r#"{"version":99,"presets":[]}"#, &[]).unwrap_err();
        assert!(matches!(err, PresetBundleError::InvalidJson(_)));
    }

    #[test]
    fn import_rejects_oversized_payload_and_capacity_overflow() {
        let huge = "a".repeat(MAX_PRESET_IMPORT_BYTES + 1);
        let err = import_user_presets_json(&huge, &[]).unwrap_err();
        assert!(matches!(err, PresetBundleError::TooLarge(_)));

        let existing: Vec<UserPreset> = (0..MAX_USER_PRESETS)
            .map(|i| sample_preset(&format!("已有预设{i}")))
            .collect();
        let exported = export_user_presets_json(&[sample_preset("超出上限")]).unwrap();
        let err = import_user_presets_json(&exported, &existing).unwrap_err();
        assert!(matches!(err, PresetBundleError::LimitExceeded(_)));
    }

    #[test]
    fn import_rejects_invalid_regex_in_preset() {
        let raw = r#"{
            "version": 1,
            "presets": [{
                "name": "坏正则",
                "enabled": ["spacing.cjk-latin"],
                "replacements": [{"from": "(unclosed", "to": "", "active": true, "is_regex": true}],
                "conversion": "none"
            }]
        }"#;
        let err = import_user_presets_json(raw, &[]).unwrap_err();
        assert!(matches!(err, PresetBundleError::InvalidRegex(_)));
    }

    #[test]
    fn import_skips_name_conflicts_without_overwriting_and_strips_unknown_rules() {
        let existing = vec![sample_preset("ExistingPreset")];
        let raw = r#"{
            "version": 1,
            "presets": [
                {
                    "name": "existingpreset",
                    "enabled": [],
                    "replacements": [],
                    "conversion": "none"
                },
                {
                    "name": "新预设",
                    "enabled": ["spacing.cjk-latin", "unknown.rule.key"],
                    "replacements": [],
                    "conversion": "none"
                }
            ]
        }"#;
        let result = import_user_presets_json(raw, &existing).expect("import succeeds");
        assert_eq!(result.imported_names, vec!["新预设".to_string()]);
        assert_eq!(result.skipped_conflicts, vec!["existingpreset".to_string()]);
        assert_eq!(result.dropped_unknown_rules, 1);
        assert_eq!(result.presets.len(), 2);
        // 原有预设保持不变，未被覆盖
        assert_eq!(result.presets[0].enabled, vec!["spacing.cjk-latin"]);
        assert_eq!(result.presets[1].enabled, vec!["spacing.cjk-latin"]);
    }
}
