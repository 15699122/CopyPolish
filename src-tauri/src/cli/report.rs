//! CLI 输出渲染：`--check` 摘要与 `--stats`（text / json）汇总。
//!
//! 统计数据完全来自引擎 `FormatOutcome` 的 `rule_hits` 与 `request_hits`，
//! 按引擎 `execution_rules()` 顺序聚合，不另写规则统计逻辑。

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;

use serde::Serialize;

use crate::engine::{execution_rules, FormatOutcome, RequestHits, RuleHit};

/// `--stats` 输出格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatsFormat {
    Text,
    Json,
}

/// 单文件处理报告。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileReport {
    pub path: String,
    pub changed: bool,
    pub total_changes: u32,
    pub rule_hits: Vec<RuleHit>,
    pub request_hits: RequestHits,
}

/// 批次汇总报告（兼容 JSON 序列化与可读文本输出）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchStatsReport {
    pub files_checked: usize,
    pub files_changed: usize,
    pub total_changes: u32,
    pub rule_hits: Vec<RuleHit>,
    pub request_hits: RequestHits,
    pub files: Vec<FileReport>,
}

impl FileReport {
    pub fn from_outcome(path: String, original: &str, outcome: &FormatOutcome) -> Self {
        Self {
            path,
            changed: outcome.text != original,
            total_changes: outcome.total_changes,
            rule_hits: outcome.rule_hits.clone(),
            request_hits: outcome.request_hits,
        }
    }
}

/// 聚合所有输入文件的命中统计，按引擎 `execution_rules()` 顺序排序。
pub fn aggregate_stats(files: Vec<FileReport>) -> BatchStatsReport {
    let mut rule_totals: HashMap<String, u32> = HashMap::new();
    let mut request_hits = RequestHits::default();
    let mut files_changed = 0usize;
    let mut total_changes = 0u32;

    for file in &files {
        if file.changed {
            files_changed += 1;
        }
        total_changes = total_changes.saturating_add(file.total_changes);
        request_hits.replacements = request_hits
            .replacements
            .saturating_add(file.request_hits.replacements);
        request_hits.conversion = request_hits
            .conversion
            .saturating_add(file.request_hits.conversion);
        for hit in &file.rule_hits {
            let entry = rule_totals.entry(hit.key.clone()).or_insert(0);
            *entry = entry.saturating_add(hit.count);
        }
    }

    let mut rule_hits = Vec::new();
    for rule in execution_rules() {
        if let Some(&count) = rule_totals.get(rule.key()) {
            if count > 0 {
                rule_hits.push(RuleHit {
                    key: rule.key().to_string(),
                    count,
                });
            }
        }
    }

    BatchStatsReport {
        files_checked: files.len(),
        files_changed,
        total_changes,
        rule_hits,
        request_hits,
        files,
    }
}

/// 将路径格式化为 unified diff header 友好的正斜杠形式。
pub fn display_path_for_diff(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn format_hit_brief(rule_hits: &[RuleHit], request_hits: RequestHits) -> String {
    let mut parts: Vec<String> = rule_hits
        .iter()
        .map(|hit| format!("{}={}", hit.key, hit.count))
        .collect();
    if request_hits.replacements > 0 {
        parts.push(format!("replacements={}", request_hits.replacements));
    }
    if request_hits.conversion > 0 {
        parts.push(format!("conversion={}", request_hits.conversion));
    }
    parts.join(", ")
}

/// 输出 `--check` 模式的可读摘要（通常写往 stderr）。
pub fn write_check_summary(report: &BatchStatsReport, out: &mut dyn Write) -> io::Result<()> {
    for file in &report.files {
        if !file.changed {
            continue;
        }
        let brief = format_hit_brief(&file.rule_hits, file.request_hits);
        if brief.is_empty() {
            writeln!(
                out,
                "需要排版：{}（{} 处改动）",
                file.path, file.total_changes
            )?;
        } else {
            writeln!(
                out,
                "需要排版：{}（{} 处改动：{}）",
                file.path, file.total_changes, brief
            )?;
        }
    }

    if report.files_changed == 0 {
        writeln!(
            out,
            "检查通过：共检查 {} 个输入，全部无需改动。",
            report.files_checked
        )
    } else {
        writeln!(
            out,
            "检查未通过：共检查 {} 个输入，{} 个需要排版（共 {} 处改动）。",
            report.files_checked, report.files_changed, report.total_changes
        )
    }
}

/// 输出 `--stats` 文本格式汇总。
pub fn write_stats_text(report: &BatchStatsReport, out: &mut dyn Write) -> io::Result<()> {
    writeln!(
        out,
        "统计摘要：检查 {} 个输入，{} 个有改动，共 {} 处改动",
        report.files_checked, report.files_changed, report.total_changes
    )?;
    if report.rule_hits.is_empty()
        && report.request_hits.replacements == 0
        && report.request_hits.conversion == 0
    {
        writeln!(out, "命中规则：无")?;
        return Ok(());
    }
    for hit in &report.rule_hits {
        writeln!(out, "  - {}: {}", hit.key, hit.count)?;
    }
    if report.request_hits.replacements > 0 {
        writeln!(
            out,
            "  - replacements: {}",
            report.request_hits.replacements
        )?;
    }
    if report.request_hits.conversion > 0 {
        writeln!(out, "  - conversion: {}", report.request_hits.conversion)?;
    }
    Ok(())
}

/// 输出 `--stats` JSON 格式汇总。
pub fn write_stats_json(report: &BatchStatsReport, out: &mut dyn Write) -> io::Result<()> {
    let json = serde_json::to_string_pretty(report)
        .map_err(|error| io::Error::other(format!("序列化统计 JSON 失败：{error}")))?;
    writeln!(out, "{json}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_stats_merges_rule_hits_in_engine_order() {
        let f1 = FileReport {
            path: "a.md".to_string(),
            changed: true,
            total_changes: 2,
            rule_hits: vec![RuleHit {
                key: "spacing.cjk-latin".to_string(),
                count: 2,
            }],
            request_hits: RequestHits::default(),
        };
        let f2 = FileReport {
            path: "b.md".to_string(),
            changed: true,
            total_changes: 3,
            rule_hits: vec![
                RuleHit {
                    key: "spacing.cjk-latin".to_string(),
                    count: 1,
                },
                RuleHit {
                    key: "spacing.cjk-number".to_string(),
                    count: 2,
                },
            ],
            request_hits: RequestHits {
                replacements: 1,
                conversion: 0,
            },
        };
        let report = aggregate_stats(vec![f1, f2]);
        assert_eq!(report.files_checked, 2);
        assert_eq!(report.files_changed, 2);
        assert_eq!(report.total_changes, 5);
        assert_eq!(report.request_hits.replacements, 1);
        assert_eq!(report.rule_hits.len(), 2);
        assert_eq!(report.rule_hits[0].count, 3);
        assert_eq!(report.rule_hits[1].count, 2);

        let mut json_buf = Vec::new();
        write_stats_json(&report, &mut json_buf).expect("write json");
        let parsed: serde_json::Value =
            serde_json::from_slice(&json_buf).expect("valid json output");
        assert_eq!(parsed["filesChecked"], 2);
        assert_eq!(parsed["filesChanged"], 2);
    }
}
