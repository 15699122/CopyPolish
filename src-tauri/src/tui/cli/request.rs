//! CLI 预设解析与请求构建（纯函数，便于无文件系统污染的单测）。

use crate::engine::{self, CharacterConversion, Preset, ReplacementPair, RuleMeta, RuleSelection};
use crate::user_settings::UserPreset;

/// 解析 `--preset` 名称：
/// 1. 内置预设 key 精确匹配优先；
/// 2. `--no-config` 模式下仅允许内置预设；
/// 3. 否则在自定义预设中按名称做 ASCII 大小写不敏感匹配。
pub(super) fn resolve_preset(
    preset_name: &str,
    user_presets: &[UserPreset],
    rules: &[RuleMeta],
    no_config: bool,
) -> Result<Preset, String> {
    if let Some(builtin) = engine::presets()
        .into_iter()
        .find(|preset| preset.key == preset_name)
    {
        return Ok(builtin);
    }
    if no_config {
        if user_presets
            .iter()
            .any(|preset| preset.name.eq_ignore_ascii_case(preset_name))
        {
            return Err("`--no-config` 下仅可使用内置预设".to_string());
        }
        return Err(format!(
            "未知预设：{preset_name}（`--no-config` 下仅可使用内置预设：copywriting、pdf-cleaning、technical-docs）"
        ));
    }
    if let Some(custom) = user_presets
        .iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(preset_name))
    {
        return Ok(custom.to_preset(rules));
    }
    Err(format!(
        "未知预设：{preset_name}（可选内置：copywriting、pdf-cleaning、technical-docs；或 rules.yaml 中的自定义预设名）"
    ))
}

/// CLI 请求的基础配置（规则选择 + 可选的替换与字符转换）。
#[derive(Clone, Debug)]
pub(super) struct ResolvedRequestConfig {
    pub selection: RuleSelection,
    pub replacements: Vec<ReplacementPair>,
    pub conversion: CharacterConversion,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_builtin_first_and_custom_case_insensitively() {
        let rules = engine::default_rules();
        let custom = vec![UserPreset {
            name: "MyDocs".to_string(),
            enabled: vec!["spacing.cjk-latin".to_string()],
            replacements: vec![ReplacementPair {
                from: r"v(\d+)".to_string(),
                to: "版本 $1".to_string(),
                active: true,
                is_regex: true,
            }],
            conversion: CharacterConversion::None,
        }];

        let builtin = resolve_preset("pdf-cleaning", &custom, &rules, false).unwrap();
        assert_eq!(builtin.key, "pdf-cleaning");

        let resolved = resolve_preset("mydocs", &custom, &rules, false).unwrap();
        assert_eq!(resolved.key, "user:MyDocs");
        assert_eq!(resolved.replacements.len(), 1);
        assert!(resolved.replacements[0].is_regex);

        let err = resolve_preset("mydocs", &custom, &rules, true).unwrap_err();
        assert!(err.contains("--no-config"));
    }

    #[test]
    fn unknown_preset_returns_helpful_error() {
        let rules = engine::default_rules();
        let err = resolve_preset("nope", &[], &rules, true).unwrap_err();
        assert!(err.contains("未知预设"));
        let err2 = resolve_preset("nope", &[], &rules, false).unwrap_err();
        assert!(err2.contains("未知预设"));
    }
}
