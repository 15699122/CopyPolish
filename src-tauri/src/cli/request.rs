//! CLI 配置加载、预设解析与请求构建（优先级链单一事实来源）。
//!
//! 优先级链：
//! - 规则集：`--rules` > `--preset` > `--config` / 共享 `rules.yaml` > 注册表默认，再叠加 `--disable` / `--enable`；
//! - 自定义替换：`--preset` > `--config` / 共享 `rules.yaml` > 空列表；
//! - 简繁转换：`--conversion` > `--preset` > `--config` / 共享 `rules.yaml` > `none`。

use std::io::Write;

use super::args::Cli;
use super::{build_selection, unknown_filter_keys};
use crate::engine::{self, CharacterConversion, Preset, ReplacementPair, RuleMeta, RuleSelection};
use crate::shared_config::{self as settings, SharedConfig};
use crate::user_settings::UserPreset;

/// CLI 请求的基础配置（规则选择 + 可选的替换与字符转换）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ResolvedRequestConfig {
    pub selection: RuleSelection,
    pub replacements: Vec<ReplacementPair>,
    pub conversion: CharacterConversion,
}

/// 按 `--no-config` / `--config <路径>` / 默认共享 `rules.yaml` 加载配置。
/// 显式 `--config` 缺失、为符号链接或 YAML 非法时直接返回错误，不静默回退。
pub(super) fn load_effective_shared_config(cli: &Cli) -> Result<Option<SharedConfig>, String> {
    if cli.no_config {
        return Ok(None);
    }
    if let Some(config_path) = &cli.config {
        return settings::load_from_explicit_config(config_path).map(Some);
    }
    Ok(settings::load_shared(false))
}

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
        "未知预设：{preset_name}（可选内置：copywriting、pdf-cleaning、technical-docs；或配置中的自定义预设名）"
    ))
}

/// 解析最终简繁转换模式：
/// - 显式传入 `--conversion <非 none>` 且当前构建未启用 `simplified-trad-conversion` 时直接报错；
/// - 否则按 `--conversion` > `--preset` > `--config`/共享 `rules.yaml` > `none` 决定，并对配置文件/预设来源执行能力归一化。
fn resolve_conversion(
    explicit: Option<CharacterConversion>,
    preset_conversion: Option<CharacterConversion>,
    shared_conversion: Option<CharacterConversion>,
) -> Result<CharacterConversion, String> {
    if let Some(requested) = explicit {
        if requested != CharacterConversion::None && !cfg!(feature = "simplified-trad-conversion") {
            return Err(format!(
                "当前构建未启用 simplified-trad-conversion 特性，不支持 --conversion {}（请使用默认特性构建，或传入 --conversion none）",
                requested.as_str()
            ));
        }
        return Ok(requested);
    }
    let inherited = preset_conversion
        .or(shared_conversion)
        .unwrap_or(CharacterConversion::None);
    Ok(settings::normalize_conversion(inherited))
}

/// 纯函数解析请求配置，便于无文件系统污染的单元测试。
pub(super) fn resolve_request_config_from_shared(
    cli: &Cli,
    rules: &[RuleMeta],
    shared_config: Option<&SharedConfig>,
) -> Result<ResolvedRequestConfig, String> {
    let shared_selection = shared_config.map(|config| config.selection.clone());
    let shared_replacements = shared_config
        .map(|config| config.replacements.clone())
        .unwrap_or_default();
    let shared_conversion = shared_config.map(|config| config.conversion);
    let user_presets = shared_config
        .map(|config| config.user_presets.as_slice())
        .unwrap_or(&[]);

    let (preset_selection, replacements, preset_conversion) = match &cli.preset {
        Some(preset_name) => {
            let preset = resolve_preset(preset_name, user_presets, rules, cli.no_config)?;
            (
                Some(preset.selection),
                preset.replacements,
                Some(preset.conversion),
            )
        }
        None => (None, shared_replacements, None),
    };

    let conversion = resolve_conversion(cli.conversion, preset_conversion, shared_conversion)?;

    Ok(ResolvedRequestConfig {
        selection: build_selection(cli, rules, shared_selection, preset_selection),
        replacements,
        conversion,
    })
}

/// 加载有效配置并解析本次 CLI 运行的完整请求配置。
pub(super) fn resolve_request_config(
    cli: &Cli,
    stderr: &mut dyn Write,
) -> Result<ResolvedRequestConfig, String> {
    let rules = engine::default_rules();
    for key in unknown_filter_keys(cli, &rules) {
        let _ = writeln!(stderr, "警告：未知的规则 key：{key}");
    }
    let shared_config = load_effective_shared_config(cli)?;
    resolve_request_config_from_shared(cli, &rules, shared_config.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::parse;

    fn cli(args: &[&str]) -> Cli {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse(&owned).unwrap()
    }

    fn sample_shared() -> SharedConfig {
        SharedConfig {
            selection: RuleSelection::Only {
                keys: vec!["spacing.cjk-latin".to_string()],
            },
            last_input: String::new(),
            replacements: vec![ReplacementPair {
                from: "cfg_from".to_string(),
                to: "cfg_to".to_string(),
                active: true,
                is_regex: false,
            }],
            conversion: CharacterConversion::TraditionalToSimplified,
            user_presets: vec![UserPreset {
                name: "MyDocs".to_string(),
                enabled: vec!["spacing.cjk-number".to_string()],
                replacements: vec![ReplacementPair {
                    from: r"v(\d+)".to_string(),
                    to: "版本 $1".to_string(),
                    active: true,
                    is_regex: true,
                }],
                conversion: CharacterConversion::SimplifiedToTaiwanWithPhrases,
            }],
        }
    }

    #[test]
    fn resolves_builtin_first_and_custom_case_insensitively() {
        let rules = engine::default_rules();
        let shared = sample_shared();

        let builtin = resolve_preset("pdf-cleaning", &shared.user_presets, &rules, false).unwrap();
        assert_eq!(builtin.key, "pdf-cleaning");

        let resolved = resolve_preset("mydocs", &shared.user_presets, &rules, false).unwrap();
        assert_eq!(resolved.key, "user:MyDocs");
        assert_eq!(resolved.replacements.len(), 1);
        assert!(resolved.replacements[0].is_regex);

        let err = resolve_preset("mydocs", &shared.user_presets, &rules, true).unwrap_err();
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

    #[test]
    fn inherits_replacements_and_conversion_from_shared_config_when_no_preset() {
        let rules = engine::default_rules();
        let shared = sample_shared();
        let resolved =
            resolve_request_config_from_shared(&cli(&["--stdin"]), &rules, Some(&shared)).unwrap();
        assert_eq!(resolved.replacements, shared.replacements);
        assert_eq!(
            resolved.conversion,
            settings::normalize_conversion(CharacterConversion::TraditionalToSimplified)
        );
    }

    #[test]
    fn preset_overrides_shared_config_and_explicit_flags_override_preset() {
        let rules = engine::default_rules();
        let shared = sample_shared();

        // --preset 覆盖 --config 的规则集、替换与转换
        let from_preset = resolve_request_config_from_shared(
            &cli(&["--stdin", "--preset", "MyDocs"]),
            &rules,
            Some(&shared),
        )
        .unwrap();
        assert_eq!(
            from_preset.selection,
            RuleSelection::Only {
                keys: vec!["spacing.cjk-number".to_string()]
            }
        );
        assert_eq!(from_preset.replacements[0].from, r"v(\d+)");
        assert_eq!(
            from_preset.conversion,
            settings::normalize_conversion(CharacterConversion::SimplifiedToTaiwanWithPhrases)
        );

        // --rules 与 --conversion 覆盖 --preset
        let overridden = resolve_request_config_from_shared(
            &cli(&[
                "--stdin",
                "--preset",
                "MyDocs",
                "--rules",
                "none",
                "--enable",
                "spacing.cjk-latin",
                "--conversion",
                "none",
            ]),
            &rules,
            Some(&shared),
        )
        .unwrap();
        assert_eq!(
            overridden.selection,
            RuleSelection::Only {
                keys: vec!["spacing.cjk-latin".to_string()]
            }
        );
        assert_eq!(overridden.replacements[0].from, r"v(\d+)");
        assert_eq!(overridden.conversion, CharacterConversion::None);
    }

    #[test]
    fn explicit_conversion_errors_when_feature_disabled() {
        let rules = engine::default_rules();
        let result = resolve_request_config_from_shared(
            &cli(&["--stdin", "--conversion", "s2twp", "--no-config"]),
            &rules,
            None,
        );
        if cfg!(feature = "simplified-trad-conversion") {
            assert_eq!(
                result.unwrap().conversion,
                CharacterConversion::SimplifiedToTaiwanWithPhrases
            );
        } else {
            let err = result.expect_err("explicit non-none conversion must fail without feature");
            assert!(err.contains("simplified-trad-conversion"), "got: {err}");
        }
    }
}
