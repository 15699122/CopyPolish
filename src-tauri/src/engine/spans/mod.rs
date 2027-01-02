//! 统一文本 span 模型与重叠仲裁。
//!
//! 本模块为 span-aware 混合管线提供统一的优先级和重叠规则，并为后续
//! TextEdit 全量迁移提供稳定基础。仲裁结果按原文位置排序，调用方可以安全地按字节区间消费。

mod arbitrate;
mod extended;
mod markdown;
mod math_latex;
mod semantic;

#[cfg(test)]
mod tests;

use super::tokenizer::detect_chemical_formulas;

pub(crate) use arbitrate::{arbitrate_spans, SpanKind, SpanPriority, TextSpan};
pub(crate) use semantic::scan_semantic_spans;

use extended::{
    scan_markdown_callout_spans, scan_markdown_footnote_spans, scan_obsidian_wikilink_spans,
};
use markdown::{
    line_ranges, scan_fenced_code_spans, scan_front_matter_spans, scan_hard_break_spans,
    scan_html_block_spans, scan_html_comment_spans, scan_indented_code_spans,
    scan_inline_code_spans, scan_inline_html_spans, scan_markdown_link_spans,
    scan_reference_definition_spans, scan_table_separator_spans, scan_url_email_spans,
};
use math_latex::{
    scan_dollar_math_spans, scan_latex_command_spans, scan_latex_delimited_spans,
    scan_typst_math_spans,
};

/// 扫描当前保护层已经支持的结构 span。
///
/// 这是结构保护的统一扫描入口，结果会被生产 span-aware 管线消费；保护结构
/// 当前仍通过内部 placeholder 承载，规则编辑逐步迁移到 TextEdit。
pub(crate) fn scan_structure_spans(text: &str) -> Vec<TextSpan> {
    let lines = line_ranges(text);
    let mut spans = Vec::new();
    scan_front_matter_spans(&lines, &mut spans);
    scan_fenced_code_spans(&lines, &mut spans);
    scan_html_comment_spans(text, &mut spans);
    scan_reference_definition_spans(&lines, &mut spans);
    scan_indented_code_spans(&lines, &mut spans);
    scan_table_separator_spans(&lines, &mut spans);
    scan_inline_code_spans(text, &mut spans);
    scan_obsidian_wikilink_spans(text, &mut spans);
    scan_markdown_footnote_spans(text, &lines, &mut spans);
    scan_markdown_callout_spans(&lines, &mut spans);
    scan_markdown_link_spans(text, &mut spans);
    scan_url_email_spans(text, &mut spans);
    scan_html_block_spans(&lines, &mut spans);
    scan_inline_html_spans(text, &mut spans);
    scan_hard_break_spans(&lines, &mut spans);
    scan_latex_delimited_spans(text, &mut spans);
    scan_latex_command_spans(text, &mut spans);
    scan_dollar_math_spans(text, &mut spans);
    scan_typst_math_spans(text, &lines, &mut spans);
    arbitrate_spans(spans)
}

/// 逐扫描器计时（`profile-stages` feature，仅本地性能分析用）。
/// 返回 (仲裁后的 span, 各扫描器耗时)。
#[cfg(feature = "profile-stages")]
pub(crate) fn scan_structure_spans_timings(
    text: &str,
) -> (Vec<TextSpan>, Vec<(&'static str, std::time::Duration)>) {
    use std::time::Instant;

    let lines = line_ranges(text);
    let mut spans = Vec::new();
    let mut timings = Vec::new();

    macro_rules! timed {
        ($name:literal, $call:expr) => {{
            let t = Instant::now();
            $call;
            timings.push(($name, t.elapsed()));
        }};
    }

    timed!("front_matter", scan_front_matter_spans(&lines, &mut spans));
    timed!("fenced_code", scan_fenced_code_spans(&lines, &mut spans));
    timed!("html_comment", scan_html_comment_spans(text, &mut spans));
    timed!(
        "reference_definition",
        scan_reference_definition_spans(&lines, &mut spans)
    );
    timed!(
        "indented_code",
        scan_indented_code_spans(&lines, &mut spans)
    );
    timed!(
        "table_separator",
        scan_table_separator_spans(&lines, &mut spans)
    );
    timed!("inline_code", scan_inline_code_spans(text, &mut spans));
    timed!(
        "obsidian_wikilinks",
        scan_obsidian_wikilink_spans(text, &mut spans)
    );
    timed!(
        "markdown_footnotes",
        scan_markdown_footnote_spans(text, &lines, &mut spans)
    );
    timed!(
        "markdown_callouts",
        scan_markdown_callout_spans(&lines, &mut spans)
    );
    timed!("markdown_links", scan_markdown_link_spans(text, &mut spans));
    timed!("url_email", scan_url_email_spans(text, &mut spans));
    timed!("html_block", scan_html_block_spans(&lines, &mut spans));
    timed!("inline_html", scan_inline_html_spans(text, &mut spans));
    timed!("hard_break", scan_hard_break_spans(&lines, &mut spans));
    timed!(
        "latex_delimited",
        scan_latex_delimited_spans(text, &mut spans)
    );
    timed!("latex_command", scan_latex_command_spans(text, &mut spans));
    timed!("dollar_math", scan_dollar_math_spans(text, &mut spans));
    timed!(
        "typst_math",
        scan_typst_math_spans(text, &lines, &mut spans)
    );
    (arbitrate_spans(spans), timings)
}

pub(crate) fn scan_all_spans(text: &str) -> Vec<TextSpan> {
    let mut spans = scan_semantic_spans(text);
    spans.extend(scan_structure_spans(text));
    arbitrate_spans(spans)
}

/// 扫描可编辑规则阶段必须避开的保护 span。
///
/// 可编辑阶段只需要不透明结构和化学式；测量、温度、科学单位与普通数学
/// 语义 span 会继续参与行内规则，因此不必在这次预扫描中生成。这样可以
/// 避免在正式保护扫描前重复执行语义扫描，同时保持 `editable_line_ranges`
/// 所需的保护边界不变。
pub(crate) fn scan_editable_protection_spans(text: &str) -> Vec<TextSpan> {
    let mut spans = detect_chemical_formulas(text)
        .into_iter()
        .filter_map(|(start, end)| TextSpan::new(start, end, SpanKind::ChemicalFormula))
        .collect::<Vec<_>>();
    spans.extend(scan_structure_spans(text));
    arbitrate_spans(spans)
}
