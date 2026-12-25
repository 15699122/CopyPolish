//! CLI 只读查询模式：`--list-rules` 与 `--list-presets`（支持 text / json）。

use std::io::Write;

use serde::Serialize;

use super::args::{Cli, ListFormat};
use super::request::load_effective_shared_config;
use crate::engine::{self, CharacterConversion, RuleMeta};
use crate::shared_config as settings;
use crate::user_settings::UserPreset;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RuleListItem<'a> {
    key: &'a str,
    section: &'a str,
    name: &'a str,
    description: &'a str,
    kind: &'static str,
    risk: &'static str,
    default: bool,
    disputed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PresetListItem {
    key: String,
    name: String,
    source: &'static str,
    description: String,
    rule_count: usize,
    enabled: Vec<String>,
    replacements_count: usize,
    conversion: &'static str,
}

/// 渲染 `--list-rules`。
pub(super) fn run_list_rules(format: ListFormat, stdout: &mut dyn Write) -> Result<(), String> {
    let rules = engine::default_rules();
    match format {
        ListFormat::Text => write_rules_text(&rules, stdout),
        ListFormat::Json => write_rules_json(&rules, stdout),
    }
}

fn write_rules_text(rules: &[RuleMeta], stdout: &mut dyn Write) -> Result<(), String> {
    for rule in rules {
        let default_tag = if rule.default { "default" } else { "optional" };
        let disputed_tag = if rule.disputed { ", disputed" } else { "" };
        writeln!(
            stdout,
            "{}\t[{} | {} | {}{}]\t{}\t{}",
            rule.key,
            rule.kind.as_str(),
            rule.risk.as_str(),
            default_tag,
            disputed_tag,
            rule.name,
            rule.description
        )
        .map_err(|error| format!("写入规则列表失败：{error}"))?;
    }
    stdout
        .flush()
        .map_err(|error| format!("刷新规则列表输出失败：{error}"))
}

fn write_rules_json(rules: &[RuleMeta], stdout: &mut dyn Write) -> Result<(), String> {
    let items: Vec<RuleListItem<'_>> = rules
        .iter()
        .map(|rule| RuleListItem {
            key: &rule.key,
            section: &rule.section,
            name: &rule.name,
            description: &rule.description,
            kind: rule.kind.as_str(),
            risk: rule.risk.as_str(),
            default: rule.default,
            disputed: rule.disputed,
        })
        .collect();
    let json = serde_json::to_string_pretty(&items)
        .map_err(|error| format!("序列化规则列表 JSON 失败：{error}"))?;
    writeln!(stdout, "{json}")
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("写入规则列表 JSON 失败：{error}"))
}

/// 渲染 `--list-presets`（尊重 `--config` 与 `--no-config`）。
pub(super) fn run_list_presets(
    cli: &Cli,
    format: ListFormat,
    stdout: &mut dyn Write,
) -> Result<(), String> {
    let rules = engine::default_rules();
    let shared_config = load_effective_shared_config(cli)?;
    let user_presets = shared_config
        .as_ref()
        .map(|config| config.user_presets.as_slice())
        .unwrap_or(&[]);
    let items = collect_preset_items(&rules, user_presets);
    match format {
        ListFormat::Text => write_presets_text(&items, stdout),
        ListFormat::Json => write_presets_json(&items, stdout),
    }
}

fn collect_preset_items(rules: &[RuleMeta], user_presets: &[UserPreset]) -> Vec<PresetListItem> {
    let mut items = Vec::new();
    for builtin in engine::presets() {
        let enabled = settings::enabled_from_selection(&builtin.selection, rules);
        items.push(PresetListItem {
            key: builtin.key,
            name: builtin.name,
            source: "builtin",
            description: builtin.description,
            rule_count: enabled.len(),
            enabled,
            replacements_count: builtin.replacements.len(),
            conversion: builtin.conversion.as_str(),
        });
    }
    for custom in user_presets {
        let preset = custom.to_preset(rules);
        let enabled = settings::enabled_from_selection(&preset.selection, rules);
        let conversion: CharacterConversion = preset.conversion;
        items.push(PresetListItem {
            key: custom.name.clone(),
            name: custom.name.clone(),
            source: "user",
            description: "自定义预设".to_string(),
            rule_count: enabled.len(),
            enabled,
            replacements_count: preset.replacements.len(),
            conversion: conversion.as_str(),
        });
    }
    items
}

fn write_presets_text(items: &[PresetListItem], stdout: &mut dyn Write) -> Result<(), String> {
    for item in items {
        writeln!(
            stdout,
            "{}\t[{} | rules={} | replacements={} | conversion={}]\t{}\t{}",
            item.key,
            item.source,
            item.rule_count,
            item.replacements_count,
            item.conversion,
            item.name,
            item.description
        )
        .map_err(|error| format!("写入预设列表失败：{error}"))?;
    }
    stdout
        .flush()
        .map_err(|error| format!("刷新预设列表输出失败：{error}"))
}

fn write_presets_json(items: &[PresetListItem], stdout: &mut dyn Write) -> Result<(), String> {
    let json = serde_json::to_string_pretty(items)
        .map_err(|error| format!("序列化预设列表 JSON 失败：{error}"))?;
    writeln!(stdout, "{json}")
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("写入预设列表 JSON 失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ReplacementPair;

    #[test]
    fn list_rules_text_and_json_cover_registered_rules() {
        let mut text_buf = Vec::new();
        run_list_rules(ListFormat::Text, &mut text_buf).unwrap();
        let text = String::from_utf8(text_buf).unwrap();
        assert!(text.contains("spacing.cjk-latin"));

        let mut json_buf = Vec::new();
        run_list_rules(ListFormat::Json, &mut json_buf).unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&json_buf).unwrap();
        let arr = parsed.as_array().expect("rules json must be array");
        assert_eq!(arr.len(), engine::default_rules().len());
        assert!(arr.iter().any(|item| item["key"] == "spacing.cjk-latin"));
    }

    #[test]
    fn collect_presets_includes_builtin_and_user_presets() {
        let rules = engine::default_rules();
        let custom = vec![UserPreset {
            name: "项目排版".to_string(),
            enabled: vec!["spacing.cjk-latin".to_string()],
            replacements: vec![ReplacementPair {
                from: "foo".to_string(),
                to: "bar".to_string(),
                active: true,
                is_regex: false,
            }],
            conversion: CharacterConversion::SimplifiedToTaiwanWithPhrases,
        }];
        let items = collect_preset_items(&rules, &custom);
        assert_eq!(items.len(), engine::presets().len() + 1);
        let user_item = items.last().unwrap();
        assert_eq!(user_item.source, "user");
        assert_eq!(user_item.key, "项目排版");
        assert_eq!(user_item.rule_count, 1);
        assert_eq!(user_item.replacements_count, 1);
        assert_eq!(user_item.conversion, "s2twp");

        let mut json_buf = Vec::new();
        write_presets_json(&items, &mut json_buf).unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&json_buf).unwrap();
        assert_eq!(parsed.as_array().unwrap().len(), items.len());
    }
}
