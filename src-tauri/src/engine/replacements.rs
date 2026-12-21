// engine/replacements.rs
// =============================================================================
// 请求层自定义替换（span 保护前执行，跳过不透明结构与化学式区间）。
// 支持默认字面量与显式 `is_regex` 模式（线性时间 Rust `regex`，无回溯）。
// =============================================================================

use regex::{Regex, RegexBuilder};
use std::collections::HashSet;

use super::model::{
    ReplacementPair, MAX_REGEX_PATTERN_BYTES, MAX_REGEX_REPLACEMENTS, REGEX_DFA_SIZE_LIMIT,
    REGEX_NEST_LIMIT, REGEX_SIZE_LIMIT,
};
use super::outcome::HitRecorder;
use super::pipeline::opaque_ranges;

/// 单条替换规则的校验问题（供 GUI 逐行内联提示）。
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ReplacementIssue {
    pub index: usize,
    pub code: String,
    pub message: String,
}

/// 已编译的替换规则。
pub(super) enum CompiledReplacement<'a> {
    Literal { from: &'a str, to: &'a str },
    Regex { regex: Regex, template: &'a str },
}

fn build_regex(pattern: &str) -> Result<Regex, regex::Error> {
    RegexBuilder::new(pattern)
        .multi_line(true)
        .unicode(true)
        .size_limit(REGEX_SIZE_LIMIT)
        .dfa_size_limit(REGEX_DFA_SIZE_LIMIT)
        .nest_limit(REGEX_NEST_LIMIT)
        .build()
}

/// 校验替换模板中的捕获组引用（`$1`、`${1}`、`${name}`、`$$`）。
/// 若引用了不存在的组号或组名，返回缺失引用描述；字面量模式下不调用。
fn find_missing_capture_group(regex: &Regex, template: &str) -> Option<String> {
    let max_group = regex.captures_len();
    let named: HashSet<&str> = regex.capture_names().flatten().collect();
    let bytes = template.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'$' {
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'$' {
            i += 1;
            continue;
        }
        if bytes[i] == b'{' {
            let start = i + 1;
            if let Some(rel_end) = template[start..].find('}') {
                let name = &template[start..start + rel_end];
                if !name.is_empty() {
                    if name.bytes().all(|b| b.is_ascii_digit()) {
                        if let Ok(idx) = name.parse::<usize>() {
                            if idx >= max_group {
                                return Some(format!("${{{name}}}"));
                            }
                        } else {
                            return Some(format!("${{{name}}}"));
                        }
                    } else if !named.contains(name) {
                        return Some(format!("${{{name}}}"));
                    }
                }
                i = start + rel_end + 1;
                continue;
            }
            // 未闭合的 `{`，交由 regex::Captures::expand 原样处理。
            continue;
        }
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let digits = &template[start..i];
            if let Ok(idx) = digits.parse::<usize>() {
                if idx >= max_group {
                    return Some(format!("${digits}"));
                }
            } else {
                return Some(format!("${digits}"));
            }
            continue;
        }
        // `regex::Captures::expand` 允许 `$name`（ASCII 字母/下划线开头，后续字母数字下划线）
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let name = &template[start..i];
            if !named.contains(name) {
                return Some(format!("${name}"));
            }
        }
    }
    None
}

fn classify_regex_error(index: usize, error: &regex::Error) -> (String, String, String) {
    let one_based = index + 1;
    match error {
        regex::Error::CompiledTooBig(_) => (
            "regex_too_complex".to_string(),
            format!("regex replacement #{one_based} exceeds the compiled size limit"),
            "正则过于复杂，超出编译大小限制。".to_string(),
        ),
        _ => (
            "invalid_regex".to_string(),
            format!("invalid regex replacement #{one_based}: syntax"),
            format!("正则语法错误：{error}"),
        ),
    }
}

/// 逐条校验替换规则（包含未激活的 `is_regex` 行），返回所有问题供 GUI 行内提示。
pub fn validate_replacements(replacements: &[ReplacementPair]) -> Vec<ReplacementIssue> {
    let mut issues = Vec::new();
    let mut regex_count = 0usize;
    for (index, pair) in replacements.iter().enumerate() {
        if !pair.is_regex {
            continue;
        }
        regex_count += 1;
        if regex_count > MAX_REGEX_REPLACEMENTS {
            issues.push(ReplacementIssue {
                index,
                code: "too_many_regex_replacements".to_string(),
                message: format!("最多支持 {MAX_REGEX_REPLACEMENTS} 条正则替换。"),
            });
            continue;
        }
        if pair.from.len() > MAX_REGEX_PATTERN_BYTES {
            issues.push(ReplacementIssue {
                index,
                code: "invalid_regex".to_string(),
                message: format!(
                    "正则表达式超过 {} KiB 上限。",
                    MAX_REGEX_PATTERN_BYTES / 1024
                ),
            });
            continue;
        }
        if pair.from.is_empty() {
            continue;
        }
        match build_regex(&pair.from) {
            Ok(regex) => {
                if let Some(missing) = find_missing_capture_group(&regex, &pair.to) {
                    issues.push(ReplacementIssue {
                        index,
                        code: "invalid_regex".to_string(),
                        message: format!("替换模板引用了不存在的捕获组 {missing}。"),
                    });
                }
            }
            Err(error) => {
                let (code, _engine_err, message) = classify_regex_error(index, &error);
                issues.push(ReplacementIssue {
                    index,
                    code,
                    message,
                });
            }
        }
    }
    issues
}

/// 编译请求中需要执行的替换项（仅编译 `active && is_regex && !from.is_empty()`）。
pub(super) fn compile_replacements<'a>(
    replacements: &'a [ReplacementPair],
) -> Result<Vec<CompiledReplacement<'a>>, String> {
    let mut compiled = Vec::with_capacity(replacements.len());
    for (index, pair) in replacements.iter().enumerate() {
        if !pair.active || pair.from.is_empty() {
            continue;
        }
        if !pair.is_regex {
            compiled.push(CompiledReplacement::Literal {
                from: &pair.from,
                to: &pair.to,
            });
            continue;
        }
        let regex = build_regex(&pair.from).map_err(|err| classify_regex_error(index, &err).1)?;
        if find_missing_capture_group(&regex, &pair.to).is_some() {
            return Err(format!(
                "regex replacement #{} references a missing capture group",
                index + 1
            ));
        }
        compiled.push(CompiledReplacement::Regex {
            regex,
            template: &pair.to,
        });
    }
    Ok(compiled)
}

fn overlaps_any(protected_ranges: &[(usize, usize)], start: usize, end: usize) -> bool {
    protected_ranges
        .iter()
        .any(|&(protected_start, protected_end)| start < protected_end && protected_start < end)
}

/// 应用已编译的自定义替换（有序、跳过不透明结构与化学式区间）。
pub(super) fn apply_compiled_replacements(
    text: &str,
    compiled: &[CompiledReplacement<'_>],
    mut recorder: Option<&mut HitRecorder>,
) -> String {
    let mut out = text.to_string();
    for item in compiled {
        let protected_ranges = opaque_ranges(&out);
        let mut next = String::with_capacity(out.len());
        let mut cursor = 0usize;
        let mut hits = 0u32;

        match item {
            CompiledReplacement::Literal { from, to } => {
                while let Some(relative_start) = out[cursor..].find(from) {
                    let start = cursor + relative_start;
                    let end = start + from.len();
                    if overlaps_any(&protected_ranges, start, end) {
                        next.push_str(&out[cursor..end]);
                    } else {
                        next.push_str(&out[cursor..start]);
                        next.push_str(to);
                        if from != to {
                            hits = hits.saturating_add(1);
                        }
                    }
                    cursor = end;
                }
            }
            CompiledReplacement::Regex { regex, template } => {
                let mut expanded = String::new();
                for caps in regex.captures_iter(&out) {
                    let Some(m) = caps.get(0) else {
                        continue;
                    };
                    let start = m.start();
                    let end = m.end();
                    // 零长度匹配不替换，避免在每个位置插入文本。
                    if start == end || overlaps_any(&protected_ranges, start, end) {
                        continue;
                    }
                    expanded.clear();
                    caps.expand(template, &mut expanded);
                    next.push_str(&out[cursor..start]);
                    next.push_str(&expanded);
                    if expanded != m.as_str() {
                        hits = hits.saturating_add(1);
                    }
                    cursor = end;
                }
            }
        }

        if let Some(rec) = recorder.as_deref_mut() {
            rec.record_replacements(hits);
        }
        next.push_str(&out[cursor..]);
        out = next;
    }
    out
}
