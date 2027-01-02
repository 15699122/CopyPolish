//! 语义边界编辑计划（生产 pipeline 迁移前的对照路径与测试辅助）。
//!
//! 从 `edit_plan.rs` 拆出，使生产 TextEdit 应用层与对照路径职责清晰分离。

use super::edit_plan::{apply_edits, arbitrate_edits, EditPriority, TextEdit};
use super::model::RuleSelection;
use super::semantic_tokens::{scan_math_expressions, scan_semantic_tokens};
use super::spans::{scan_all_spans, SpanKind, SpanPriority, TextSpan};
use super::tokenizer::{classify, CharKind};
use super::unicode_boundaries::{units, BoundaryStrategy, ScriptClass};

/// 为已经仲裁的语义 span 生成边界编辑计划。
///
/// 该函数是生产 pipeline 迁移前的对照路径：只处理最终保留下来的
/// `Measurement` / `Temperature` / `ScientificUnit` / `MathExpression` /
/// `LatexMath` span，结构 span 内部不会生成编辑。温标的数字与符号间距
/// 继续 `25°C` / `4℃` 的既有语义；文本边界受规则选择门控。
pub(crate) fn plan_semantic_boundary_edits(text: &str) -> Vec<TextEdit> {
    plan_semantic_boundary_edits_with_selection(text, &RuleSelection::All)
}

/// 文本边界（Han↔Latin / Han↔Digit）的规则启用门控，
/// 对齐生产 pipeline 中 `spacing.cjk-latin` / `spacing.cjk-number` 的选择语义。
#[derive(Clone, Copy, Debug)]
struct TextBoundaryGate {
    cjk_latin: bool,
    cjk_number: bool,
}

impl TextBoundaryGate {
    fn from_selection(selection: &RuleSelection) -> Self {
        fn enabled(selection: &RuleSelection, key: &str) -> bool {
            match selection {
                RuleSelection::All => true,
                RuleSelection::None => false,
                RuleSelection::Defaults => {
                    super::registry::enabled_defaults().iter().any(|k| k == key)
                }
                RuleSelection::Only { keys } => keys.iter().any(|k| k == key),
            }
        }
        Self {
            cjk_latin: enabled(selection, super::registry::keys::SPACING_CJK_LATIN),
            cjk_number: enabled(selection, super::registry::keys::SPACING_CJK_NUMBER),
        }
    }

    fn allows(&self, pair: (ScriptClass, ScriptClass)) -> bool {
        use ScriptClass::{Digit, Han, Latin};
        match pair {
            (Han, Latin) | (Latin, Han) => self.cjk_latin,
            (Han, Digit) | (Digit, Han) => self.cjk_number,
            _ => false,
        }
    }
}

pub(crate) fn plan_semantic_boundary_edits_with_selection(
    text: &str,
    selection: &RuleSelection,
) -> Vec<TextEdit> {
    let gate = TextBoundaryGate::from_selection(selection);
    let spans = scan_all_spans(text);
    // 参与边界处理的 span：语义原子 + 美元定界的 LaTeX 数学（结构保护）。
    let relevant: Vec<(usize, usize, SpanKind)> = spans
        .iter()
        .filter_map(|span| match span.kind {
            SpanKind::Measurement
            | SpanKind::Temperature
            | SpanKind::ScientificUnit
            | SpanKind::MathExpression
            | SpanKind::LatexMath
            | SpanKind::TypstMath => Some((span.start, span.end, span.kind)),
            _ => None,
        })
        .collect();

    let mut edits = Vec::new();
    for (start, end, kind) in relevant {
        // 数字|单位 拆分仅适用于非温度、非百分号类计量单位；
        // 温度与百分号类保持「数字紧贴符号」，边界空格交给边缘处理。
        let mut percent_like = false;
        if matches!(kind, SpanKind::Measurement | SpanKind::ScientificUnit) {
            for token in scan_semantic_tokens(text) {
                if token.start != start || token.end != end {
                    continue;
                }
                let unit = &text[token.unit_start..token.end];
                percent_like = matches!(unit, "%" | "％" | "‰");
                if !percent_like
                    && token.kind != super::semantic_tokens::SemanticTokenKind::Temperature
                    && token.number_end == token.unit_start
                    && next_char_range(text, token.unit_start).is_some()
                    && !scan_math_expressions(text)
                        .iter()
                        .any(|&(math_start, math_end)| {
                            math_start <= token.start && token.number_end <= math_end
                        })
                {
                    edits.push(
                        TextEdit::new(
                            text,
                            token.unit_start,
                            token.unit_start,
                            " ",
                            EditPriority::SemanticAtomic,
                        )
                        .expect("semantic unit edit must use valid UTF-8 boundaries"),
                    );
                }
                break;
            }
        }

        // 边缘处理：span 与直接相邻汉字之间插入空格。对齐生产管线中
        // 数学表达式占位符补空格、温标符号规则与百分号-中文规则的行为；
        // 覆盖检查会吸收文本边界在同一位置的零宽插入，避免双空格。
        let edge_handled = matches!(
            kind,
            SpanKind::Temperature
                | SpanKind::MathExpression
                | SpanKind::LatexMath
                | SpanKind::TypstMath
        ) || percent_like;
        if edge_handled {
            if let Some((before_start, before_end, before)) = previous_char_range(text, start) {
                if classify(before) == CharKind::Cjk {
                    edits.push(
                        TextEdit::new(
                            text,
                            before_start,
                            before_end,
                            format!("{before} "),
                            EditPriority::SemanticAtomic,
                        )
                        .expect("semantic edge edit must use valid UTF-8 boundaries"),
                    );
                }
            }
            if let Some((after_start, after_end, after)) = next_char_range(text, end) {
                if classify(after) == CharKind::Cjk {
                    edits.push(
                        TextEdit::new(
                            text,
                            after_start,
                            after_end,
                            format!(" {after}"),
                            EditPriority::SemanticAtomic,
                        )
                        .expect("semantic edge edit must use valid UTF-8 boundaries"),
                    );
                }
            }
        }
    }

    // 文本边界（对齐 spacing.cjk-latin / spacing.cjk-number 的核心行为）：
    // Han↔Latin、Han↔Digit 直接相邻时插入空格；数学运算符 ↔ Han 边界归入
    // cjk-number（对应 break_han_math_boundaries）。以 grapheme cluster 为
    // 判定单位，且不插入任何结构/语义 span 内部；受规则选择门控。
    let text_boundary_edits = plan_text_boundary_edits(text, &spans, &edits, &gate);
    edits.extend(text_boundary_edits);

    // 扩展边界（对齐 cn_en_space 的 break_emphasis_boundaries /
    // break_superscript_unit_boundaries）：Markdown 单星强调片段与
    // Unicode 上标结尾科学单位片段，受 spacing.cjk-latin 门控。
    if gate.cjk_latin {
        let extended_edits = plan_extended_boundary_edits(text, &spans, &edits);
        edits.extend(extended_edits);
    }

    // Inline placeholder 边缘补空格（对齐 space_around_inline_placeholders，
    // 无条件执行）：行内代码 / 链接 / 行内 HTML / 化学式等非可编辑片段
    // 与任意非空白前字符、非空白非全角标点后字符之间插入空格。
    let inline_edge_edits = plan_inline_placeholder_edge_edits(text, &spans, &edits);
    edits.extend(inline_edge_edits);

    // 未闭合反引号 delimiter 仅保护反引号串本身（对齐 protect_inline_code），
    // 同样获得边缘补空格。
    let unclosed_edits = plan_unclosed_backtick_edits(text, &spans, &edits);
    edits.extend(unclosed_edits);

    arbitrate_edits(edits)
}

/// Inline placeholder 边缘补空格：
/// - before：span 前任意非空白字符 → 插入空格（含全角标点，如 `、Fe²⁺`）；
/// - after：span 后非空白且不属于全角标点排除集的字符 → 插入空格。
fn plan_inline_placeholder_edge_edits(
    text: &str,
    spans: &[TextSpan],
    existing: &[TextEdit],
) -> Vec<TextEdit> {
    const AFTER_EXCLUDED: &[char] = &[
        '，', '。', '；', '：', '！', '？', '、', '）', '】', '》', '」', '』',
    ];
    let mut edits: Vec<TextEdit> = Vec::new();
    for span in spans {
        if span.priority == SpanPriority::Editable {
            continue;
        }
        // 仅处理「行内」保护片段：块级结构（fenced/indented code、HTML block、
        // front matter 等）整行保持原样，不补边界空格。
        if !matches!(
            span.kind,
            SpanKind::InlineCode
                | SpanKind::MarkdownLink
                | SpanKind::InlineHtml
                | SpanKind::ChemicalFormula
        ) {
            continue;
        }

        fn covered(existing: &[TextEdit], edits: &[TextEdit], boundary: usize) -> bool {
            existing
                .iter()
                .chain(edits.iter())
                .any(|edit: &TextEdit| boundary >= edit.start && boundary <= edit.end)
        }

        if let Some((before_start, before_end, before)) = previous_char_range(text, span.start) {
            if before != ' ' && !covered(existing, &edits, span.start) {
                if let Ok(edit) = TextEdit::new(
                    text,
                    before_start,
                    before_end,
                    format!("{before} "),
                    EditPriority::Editable,
                ) {
                    edits.push(edit);
                }
            }
        }
        if let Some((after_start, after_end, after)) = next_char_range(text, span.end) {
            if after != ' '
                && !AFTER_EXCLUDED.contains(&after)
                && !covered(existing, &edits, span.end)
            {
                if let Ok(edit) = TextEdit::new(
                    text,
                    after_start,
                    after_end,
                    format!(" {after}"),
                    EditPriority::Editable,
                ) {
                    edits.push(edit);
                }
            }
        }
    }
    edits
}

/// 未闭合反引号 delimiter 的边缘补空格。
fn plan_unclosed_backtick_edits(
    text: &str,
    spans: &[TextSpan],
    existing: &[TextEdit],
) -> Vec<TextEdit> {
    const AFTER_EXCLUDED: &[char] = &[
        '，', '。', '；', '：', '！', '？', '、', '）', '】', '》', '」', '』',
    ];
    let code_spans: Vec<&TextSpan> = spans
        .iter()
        .filter(|span| span.kind == SpanKind::InlineCode)
        .collect();
    let bytes = text.as_bytes();
    let mut edits: Vec<TextEdit> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            index += 1;
            continue;
        }
        let run_start = index;
        while index < bytes.len() && bytes[index] == b'`' {
            index += 1;
        }
        let run_end = index;
        // 属于已闭合行内代码或任何结构 span（fenced 围栏等）的反引号不处理。
        let inside_structure = spans.iter().any(|span| {
            span.priority == SpanPriority::OpaqueStructure
                && span.start < run_end
                && run_start < span.end
        });
        if inside_structure
            || code_spans
                .iter()
                .any(|span| span.start < run_end && run_start < span.end)
        {
            continue;
        }

        fn covered(existing: &[TextEdit], edits: &[TextEdit], boundary: usize) -> bool {
            existing
                .iter()
                .chain(edits.iter())
                .any(|edit: &TextEdit| boundary >= edit.start && boundary <= edit.end)
        }

        if let Some((before_start, before_end, before)) = previous_char_range(text, run_start) {
            if before != ' '
                && !covered(existing, &edits, run_start)
                && !covered(existing, &edits, before_start)
            {
                if let Ok(edit) = TextEdit::new(
                    text,
                    before_start,
                    before_end,
                    format!("{before} "),
                    EditPriority::Editable,
                ) {
                    edits.push(edit);
                }
            }
        }
        if let Some((after_start, after_end, after)) = next_char_range(text, index) {
            if after != ' ' && !AFTER_EXCLUDED.contains(&after) && !covered(existing, &edits, index)
            {
                if let Ok(edit) = TextEdit::new(
                    text,
                    after_start,
                    after_end,
                    format!(" {after}"),
                    EditPriority::Editable,
                ) {
                    edits.push(edit);
                }
            }
        }
    }
    edits
}

/// 扩展边界：Markdown 单星强调片段（`*word*`）与以 Unicode 上标结尾的
/// 科学单位片段（如 `mg·mL⁻¹`）同 CJK 直接相邻时插入空格。
fn plan_extended_boundary_edits(
    text: &str,
    spans: &[TextSpan],
    existing: &[TextEdit],
) -> Vec<TextEdit> {
    use std::sync::OnceLock;

    fn regexes() -> &'static (regex::Regex, regex::Regex, regex::Regex, regex::Regex) {
        static RE: OnceLock<(regex::Regex, regex::Regex, regex::Regex, regex::Regex)> =
            OnceLock::new();
        RE.get_or_init(|| {
            let cjk = r"\u{3400}-\u{4dbf}\u{4e00}-\u{9fff}\u{f900}-\u{faff}";
            let superscript_unit = format!(
                r"[A-Za-z][A-Za-z0-9]*(?:[·⋅][A-Za-z0-9]+)*[{}]+",
                "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾"
            );
            (
                regex::Regex::new(&format!(r"([{cjk}])(\*[A-Za-z]+\*)"))
                    .expect("invalid emphasis-before regex"),
                regex::Regex::new(&format!(r"(\*[A-Za-z]+\*)([{cjk}<>=])"))
                    .expect("invalid emphasis-after regex"),
                regex::Regex::new(&format!(r"([{cjk}])({superscript_unit})"))
                    .expect("invalid superscript-before regex"),
                regex::Regex::new(&format!(r"({superscript_unit})([{cjk}])"))
                    .expect("invalid superscript-after regex"),
            )
        })
    }

    let (emphasis_before, emphasis_after, unit_before, unit_after) = regexes();
    let mut edits: Vec<TextEdit> = Vec::new();

    fn inside_span(spans: &[TextSpan], start: usize, end: usize) -> bool {
        spans
            .iter()
            .any(|span| span.start < end && start < span.end)
    }

    fn push_boundary(
        text: &str,
        boundary: usize,
        spans: &[TextSpan],
        existing: &[TextEdit],
        edits: &mut Vec<TextEdit>,
    ) {
        if inside_span(spans, boundary.saturating_sub(1), boundary + 1) {
            return;
        }
        let already_covered = existing
            .iter()
            .chain(edits.iter())
            .any(|edit: &TextEdit| boundary >= edit.start && boundary <= edit.end);
        if !already_covered {
            if let Ok(edit) = TextEdit::new(text, boundary, boundary, " ", EditPriority::Editable) {
                edits.push(edit);
            }
        }
    }

    for captures in emphasis_before.captures_iter(text) {
        let group2 = captures.get(2).expect("capture 2 exists");
        push_boundary(text, group2.start(), spans, existing, &mut edits);
    }
    for captures in emphasis_after.captures_iter(text) {
        let group2 = captures.get(2).expect("capture 2 exists");
        push_boundary(text, group2.start(), spans, existing, &mut edits);
    }
    for captures in unit_before.captures_iter(text) {
        let group2 = captures.get(2).expect("capture 2 exists");
        push_boundary(text, group2.start(), spans, existing, &mut edits);
    }
    for captures in unit_after.captures_iter(text) {
        let group1 = captures.get(1).expect("capture 1 exists");
        push_boundary(text, group1.end(), spans, existing, &mut edits);
    }

    edits
}

/// 为 Han↔Latin / Han↔Digit 直接相邻边界生成零宽插入编辑。
fn plan_text_boundary_edits(
    text: &str,
    spans: &[TextSpan],
    existing: &[TextEdit],
    gate: &TextBoundaryGate,
) -> Vec<TextEdit> {
    const MATH_OPERATORS: &[char] = &['∂', '±', '×', '≈', '≤', '≥'];
    let mut edits = Vec::new();
    let units = units(text, BoundaryStrategy::Graphemes);
    for pair in units.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        let boundary = right.byte_start;
        let inside_span = spans
            .iter()
            .any(|span| span.start < boundary && boundary < span.end);
        if inside_span {
            continue;
        }
        let needs_space = gate.allows((left.script, right.script))
            || (gate.cjk_number
                && matches!(
                    (left.script, right.script),
                    (ScriptClass::Han, ScriptClass::Other) | (ScriptClass::Other, ScriptClass::Han)
                )
                && (MATH_OPERATORS.contains(&right.text.chars().next().unwrap_or_default())
                    || MATH_OPERATORS.contains(&left.text.chars().next().unwrap_or_default())));
        if needs_space {
            let already_covered = existing
                .iter()
                .any(|edit: &TextEdit| boundary >= edit.start && boundary <= edit.end);
            if !already_covered {
                if let Ok(edit) =
                    TextEdit::new(text, boundary, boundary, " ", EditPriority::Editable)
                {
                    edits.push(edit);
                }
            }
        }
    }
    edits
}

fn previous_char_range(text: &str, index: usize) -> Option<(usize, usize, char)> {
    text[..index]
        .char_indices()
        .next_back()
        .map(|(start, ch)| (start, index, ch))
}

/// 测试入口：对原文仅应用单位/数学语义边界编辑。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn format_units_and_math_via_edits(text: &str, selection: &RuleSelection) -> String {
    apply_edits(
        text,
        &plan_semantic_boundary_edits_with_selection(text, selection),
    )
    .expect("semantic boundary edits must apply cleanly")
}

fn next_char_range(text: &str, index: usize) -> Option<(usize, usize, char)> {
    let ch = text[index..].chars().next()?;
    Some((index, index + ch.len_utf8(), ch))
}
