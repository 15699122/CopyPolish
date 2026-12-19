// engine/outcome.rs
// =============================================================================
// 格式化详细结果：按规则命中统计（`rule_hits`）与结构化差异（`diff`）。
//
// - `format_text` 仍保持零观察者路径与原有签名；
// - `format_text_detailed` 收集每条规则、自定义替换与简繁转换的命中计数，
//   并按需计算带长度上限与超时保护的结构化 diff；
// - diff 在原始输入与最终输出之间按行对齐，改动行对内按 grapheme cluster
//   细化（不拆分 emoji ZWJ 序列与组合附加符），确保：
//     Equal + Insert 拼接 == 最终输出
//     Equal + Delete 拼接 == 原始输入
// =============================================================================

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use similar::{Algorithm, ChangeTag, DiffOp as SimilarDiffOp, TextDiff};
use unicode_segmentation::UnicodeSegmentation;

use super::registry::execution_rules;

/// 允许生成结构化 diff 的最大 Unicode code point 数（对齐前端 VERY_LONG_TEXT_THRESHOLD）。
pub const MAX_DIFF_CODE_POINTS: usize = 200_000;

/// 结构化 diff 计算截止时间（毫秒）。
pub const DIFF_TIMEOUT_MS: u64 = 200;

/// 详细格式化选项。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatOptions {
    #[serde(default)]
    pub include_diff: bool,
}

/// 单条规则命中统计（仅保留 count > 0 的规则，按执行顺序排列）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleHit {
    pub key: String,
    pub count: u32,
}

/// 请求层阶段命中统计（自定义字面量替换与简繁转换）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestHits {
    pub replacements: u32,
    pub conversion: u32,
}

/// 结构化 diff 片段操作类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffOp {
    Equal,
    Insert,
    Delete,
}

/// 结构化 diff 片段。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffSegment {
    pub op: DiffOp,
    pub text: String,
}

/// diff 未生成原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffSkipReason {
    TooLarge,
    Timeout,
}

/// `format_text_detailed` 的返回值。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatOutcome {
    pub text: String,
    pub rule_hits: Vec<RuleHit>,
    pub request_hits: RequestHits,
    /// 总改动处数：diff 可用时为非 Equal 连续改动区块数；否则回落为规则与请求层命中之和。
    pub total_changes: u32,
    pub diff: Option<Vec<DiffSegment>>,
    pub diff_skipped: Option<DiffSkipReason>,
}

/// 管线内部使用的命中记录器。
#[derive(Default)]
pub(crate) struct HitRecorder {
    counts: HashMap<&'static str, u32>,
    request_hits: RequestHits,
}

impl HitRecorder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn record_rule(&mut self, key: &'static str, delta: u32) {
        if delta == 0 {
            return;
        }
        let entry = self.counts.entry(key).or_insert(0);
        *entry = entry.saturating_add(delta);
    }

    pub(crate) fn record_fragment_change(&mut self, key: &'static str, before: &str, after: &str) {
        if before == after {
            return;
        }
        let hunks = count_change_hunks(before, after);
        self.record_rule(key, hunks.max(1));
    }

    pub(crate) fn record_replacements(&mut self, delta: u32) {
        self.request_hits.replacements = self.request_hits.replacements.saturating_add(delta);
    }

    #[cfg(feature = "simplified-trad-conversion")]
    pub(crate) fn record_conversion(&mut self, before: &str, after: &str) {
        if before == after {
            return;
        }
        let hunks = count_change_hunks(before, after).max(1);
        self.request_hits.conversion = self.request_hits.conversion.saturating_add(hunks);
    }

    pub(crate) fn finish(self) -> (Vec<RuleHit>, RequestHits) {
        let mut rule_hits = Vec::new();
        for rule in execution_rules() {
            if let Some(&count) = self.counts.get(rule.key()) {
                if count > 0 {
                    rule_hits.push(RuleHit {
                        key: rule.key().to_string(),
                        count,
                    });
                }
            }
        }
        (rule_hits, self.request_hits)
    }
}

/// 统计单行/短片段前后文本的连续改动区块（hunk）数量。
pub(crate) fn count_change_hunks(before: &str, after: &str) -> u32 {
    if before == after {
        return 0;
    }

    let mut b_start = 0usize;
    let mut a_start = 0usize;
    for (bc, ac) in before.chars().zip(after.chars()) {
        if bc != ac {
            break;
        }
        b_start += bc.len_utf8();
        a_start += ac.len_utf8();
    }

    let mut b_end = before.len();
    let mut a_end = after.len();
    for (bc, ac) in before[b_start..]
        .chars()
        .rev()
        .zip(after[a_start..].chars().rev())
    {
        if bc != ac {
            break;
        }
        b_end -= bc.len_utf8();
        a_end -= ac.len_utf8();
    }

    let b_mid = &before[b_start..b_end];
    let a_mid = &after[a_start..a_end];
    if b_mid.is_empty() || a_mid.is_empty() {
        return 1;
    }

    let deadline = Instant::now() + Duration::from_millis(20);
    let diff = TextDiff::configure()
        .algorithm(Algorithm::Myers)
        .deadline(deadline)
        .diff_chars(b_mid, a_mid);

    let mut hunks = 0u32;
    let mut in_change = false;
    for op in diff.ops() {
        if matches!(op, SimilarDiffOp::Equal { .. }) {
            in_change = false;
        } else if !in_change {
            hunks = hunks.saturating_add(1);
            in_change = true;
        }
    }
    hunks.max(1)
}

/// 组装 `FormatOutcome`：汇总命中统计，并在需要时计算带保护的结构化 diff。
pub(crate) fn build_outcome(
    original: &str,
    formatted: String,
    recorder: HitRecorder,
    opts: &FormatOptions,
) -> FormatOutcome {
    let (rule_hits, request_hits) = recorder.finish();
    let recorded_sum: u32 = rule_hits
        .iter()
        .fold(0u32, |acc, hit| acc.saturating_add(hit.count))
        .saturating_add(request_hits.replacements)
        .saturating_add(request_hits.conversion);

    if original == formatted {
        let diff = if opts.include_diff {
            Some(if original.is_empty() {
                Vec::new()
            } else {
                vec![DiffSegment {
                    op: DiffOp::Equal,
                    text: original.to_string(),
                }]
            })
        } else {
            None
        };
        return FormatOutcome {
            text: formatted,
            rule_hits,
            request_hits,
            total_changes: 0,
            diff,
            diff_skipped: None,
        };
    }

    if !opts.include_diff {
        return FormatOutcome {
            text: formatted,
            rule_hits,
            request_hits,
            total_changes: recorded_sum.max(1),
            diff: None,
            diff_skipped: None,
        };
    }

    if exceeds_diff_size_limit(original, &formatted) {
        return FormatOutcome {
            text: formatted,
            rule_hits,
            request_hits,
            total_changes: recorded_sum.max(1),
            diff: None,
            diff_skipped: Some(DiffSkipReason::TooLarge),
        };
    }

    let deadline = Instant::now() + Duration::from_millis(DIFF_TIMEOUT_MS);
    match compute_structured_diff(original, &formatted, deadline) {
        Ok(segments) => {
            let total_changes = count_diff_change_groups(&segments);
            FormatOutcome {
                text: formatted,
                rule_hits,
                request_hits,
                total_changes,
                diff: Some(segments),
                diff_skipped: None,
            }
        }
        Err(reason) => FormatOutcome {
            text: formatted,
            rule_hits,
            request_hits,
            total_changes: recorded_sum.max(1),
            diff: None,
            diff_skipped: Some(reason),
        },
    }
}

fn exceeds_diff_size_limit(original: &str, formatted: &str) -> bool {
    original.chars().count() > MAX_DIFF_CODE_POINTS
        || formatted.chars().count() > MAX_DIFF_CODE_POINTS
}

fn count_diff_change_groups(segments: &[DiffSegment]) -> u32 {
    let mut groups = 0u32;
    let mut in_change = false;
    for seg in segments {
        if seg.op == DiffOp::Equal {
            in_change = false;
        } else if !in_change {
            groups = groups.saturating_add(1);
            in_change = true;
        }
    }
    groups
}

fn push_segment(out: &mut Vec<DiffSegment>, op: DiffOp, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.op == op {
            last.text.push_str(text);
            return;
        }
    }
    out.push(DiffSegment {
        op,
        text: text.to_string(),
    });
}

/// 计算原文与输出之间的结构化 diff：先按行对齐，再对替换块做 grapheme 级细化。
fn compute_structured_diff(
    original: &str,
    formatted: &str,
    deadline: Instant,
) -> Result<Vec<DiffSegment>, DiffSkipReason> {
    let old_lines: Vec<&str> = original.split_inclusive('\n').collect();
    let new_lines: Vec<&str> = formatted.split_inclusive('\n').collect();

    let line_diff = TextDiff::configure()
        .algorithm(Algorithm::Myers)
        .deadline(deadline)
        .diff_slices(&old_lines, &new_lines);

    if Instant::now() >= deadline {
        return Err(DiffSkipReason::Timeout);
    }

    let mut segments = Vec::new();
    for op in line_diff.ops() {
        if Instant::now() >= deadline {
            return Err(DiffSkipReason::Timeout);
        }
        match *op {
            SimilarDiffOp::Equal { old_index, len, .. } => {
                for line in &old_lines[old_index..old_index + len] {
                    push_segment(&mut segments, DiffOp::Equal, line);
                }
            }
            SimilarDiffOp::Delete {
                old_index, old_len, ..
            } => {
                for line in &old_lines[old_index..old_index + old_len] {
                    push_segment(&mut segments, DiffOp::Delete, line);
                }
            }
            SimilarDiffOp::Insert {
                new_index, new_len, ..
            } => {
                for line in &new_lines[new_index..new_index + new_len] {
                    push_segment(&mut segments, DiffOp::Insert, line);
                }
            }
            SimilarDiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                let old_chunk: String = old_lines[old_index..old_index + old_len].concat();
                let new_chunk: String = new_lines[new_index..new_index + new_len].concat();
                let old_graphemes: Vec<&str> = old_chunk.graphemes(true).collect();
                let new_graphemes: Vec<&str> = new_chunk.graphemes(true).collect();

                let grapheme_diff = TextDiff::configure()
                    .algorithm(Algorithm::Myers)
                    .deadline(deadline)
                    .diff_slices(&old_graphemes, &new_graphemes);

                if Instant::now() >= deadline {
                    return Err(DiffSkipReason::Timeout);
                }

                for change in grapheme_diff.iter_all_changes() {
                    let op = match change.tag() {
                        ChangeTag::Equal => DiffOp::Equal,
                        ChangeTag::Insert => DiffOp::Insert,
                        ChangeTag::Delete => DiffOp::Delete,
                    };
                    push_segment(&mut segments, op, change.value());
                }
            }
        }
    }

    Ok(segments)
}

/// 生成标准 unified diff（复用 `similar` 及统一的长度上限与超时保护）。
///
/// - 原文与输出一致时返回空字符串；
/// - 超出 `MAX_DIFF_CODE_POINTS` 时返回 `Err(DiffSkipReason::TooLarge)`；
/// - 超过 `DIFF_TIMEOUT_MS` 时返回 `Err(DiffSkipReason::Timeout)`。
pub fn render_unified_diff(
    original: &str,
    formatted: &str,
    old_header: &str,
    new_header: &str,
) -> Result<String, DiffSkipReason> {
    if original == formatted {
        return Ok(String::new());
    }
    if exceeds_diff_size_limit(original, formatted) {
        return Err(DiffSkipReason::TooLarge);
    }

    let deadline = Instant::now() + Duration::from_millis(DIFF_TIMEOUT_MS);
    let diff = TextDiff::configure()
        .algorithm(Algorithm::Myers)
        .deadline(deadline)
        .diff_lines(original, formatted);

    if Instant::now() >= deadline {
        return Err(DiffSkipReason::Timeout);
    }

    Ok(diff
        .unified_diff()
        .context_radius(3)
        .header(old_header, new_header)
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_change_hunks_counts_separate_edits() {
        assert_eq!(count_change_hunks("abc", "abc"), 0);
        assert_eq!(count_change_hunks("在GitHub上", "在 GitHub 上"), 2);
        assert_eq!(count_change_hunks("你好,世界!", "你好，世界！"), 2);
        assert_eq!(count_change_hunks("德国队！！", "德国队！"), 1);
    }

    #[test]
    fn structured_diff_preserves_invariants_and_graphemes() {
        let original = "在GitHub上👨‍👩‍👧花了5000元\r\n第二行！";
        let formatted = "在 GitHub 上👨‍👩‍👧花了 5000 元\r\n第二行！";
        let deadline = Instant::now() + Duration::from_millis(DIFF_TIMEOUT_MS);
        let segs = compute_structured_diff(original, formatted, deadline).unwrap();

        let reconstructed_old: String = segs
            .iter()
            .filter(|s| s.op != DiffOp::Insert)
            .map(|s| s.text.as_str())
            .collect();
        let reconstructed_new: String = segs
            .iter()
            .filter(|s| s.op != DiffOp::Delete)
            .map(|s| s.text.as_str())
            .collect();

        assert_eq!(reconstructed_old, original);
        assert_eq!(reconstructed_new, formatted);
        assert!(segs.iter().any(|s| s.text.contains("👨‍👩‍👧")));
    }

    #[test]
    fn structured_diff_respects_expired_deadline() {
        let original = "第一行测试内容\n第二行测试内容";
        let formatted = "第一行 修改后内容\n第二行 修改后内容";
        let expired = Instant::now() - Duration::from_millis(1);
        let result = compute_structured_diff(original, formatted, expired);
        assert_eq!(result, Err(DiffSkipReason::Timeout));
    }

    #[test]
    fn render_unified_diff_formats_headers_hunks_and_guards_large_inputs() {
        assert_eq!(
            render_unified_diff("相同文本\n", "相同文本\n", "a/demo.md", "b/demo.md"),
            Ok(String::new())
        );

        let diff = render_unified_diff(
            "第一行\n在LeanCloud上\n第三行\n",
            "第一行\n在 LeanCloud 上\n第三行\n",
            "a/demo.md",
            "b/demo.md",
        )
        .expect("unified diff should succeed");
        assert!(diff.contains("--- a/demo.md"));
        assert!(diff.contains("+++ b/demo.md"));
        assert!(diff.contains("-在LeanCloud上"));
        assert!(diff.contains("+在 LeanCloud 上"));

        let oversized = "中".repeat(MAX_DIFF_CODE_POINTS + 1);
        let oversized_changed = format!("{oversized}!");
        assert_eq!(
            render_unified_diff(&oversized, &oversized_changed, "a/big.txt", "b/big.txt"),
            Err(DiffSkipReason::TooLarge)
        );
    }
}
