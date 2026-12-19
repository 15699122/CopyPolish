//! TextEdit 计划与冲突仲裁。
//!
//! 本模块是 Span → TextEdit 迁移基础设施。标点/名词规范化阶段通过
//! `apply_editable_rules`、全角标点清理阶段通过 `apply_protected_text_rules`
//! 接入生产 pipeline；编辑使用原文 UTF-8 字节区间，先校验边界，再按优先级
//! 仲裁，最后从后向前应用。

use super::model::RuleSelection;
use super::outcome::HitRecorder;
use super::registry::{execution_rules, RulePhase};
use super::spans::{
    scan_all_spans, scan_editable_protection_spans, SpanKind, SpanPriority, TextSpan,
};

#[cfg(test)]
pub(crate) use super::edit_plan_semantic::{
    format_units_and_math_via_edits, plan_semantic_boundary_edits,
};

const EDITABLE_PHASES: &[RulePhase] = &[
    RulePhase::Cleanup,
    RulePhase::PunctuationNormalization,
    RulePhase::NamingNormalization,
];

/// 结构边界、文本边界与 FinalCleanup 阶段在受保护文本（占位符已就位）上执行：
/// 这些规则可能互相生成新的处理边界（如直角引号转换产生新的全角标点），
/// 因此保持 `execution_rules()` 的全局顺序逐条应用；占位符行与空行跳过，
/// 其余整行作为可编辑区间生成 TextEdit。
const PROTECTED_TEXT_PHASES: &[RulePhase] = &[
    RulePhase::StructureBoundary,
    RulePhase::TextBoundary,
    RulePhase::FinalCleanup,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum EditPriority {
    Editable = 0,
    SemanticAtomic = 1,
    OpaqueStructure = 2,
}

impl From<SpanPriority> for EditPriority {
    fn from(priority: SpanPriority) -> Self {
        match priority {
            SpanPriority::Editable => Self::Editable,
            SpanPriority::SemanticAtomic => Self::SemanticAtomic,
            SpanPriority::OpaqueStructure => Self::OpaqueStructure,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextEdit {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    pub priority: EditPriority,
}

impl TextEdit {
    pub(crate) fn new(
        text: &str,
        start: usize,
        end: usize,
        replacement: impl Into<String>,
        priority: EditPriority,
    ) -> Result<Self, String> {
        if start > end {
            return Err(format!("invalid edit range: {start}..{end}"));
        }
        if end > text.len() {
            return Err(format!("edit range exceeds text: {start}..{end}"));
        }
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(format!("edit range splits UTF-8 text: {start}..{end}"));
        }
        Ok(Self {
            start,
            end,
            replacement: replacement.into(),
            priority,
        })
    }

    fn len(&self) -> usize {
        self.end - self.start
    }

    fn conflicts(&self, other: &Self) -> bool {
        match (self.start == self.end, other.start == other.end) {
            (true, true) => self.start == other.start,
            (true, false) => self.start > other.start && self.start < other.end,
            (false, true) => other.start > self.start && other.start < self.end,
            (false, false) => self.start < other.end && other.start < self.end,
        }
    }
}

/// 选择不重叠编辑：优先级更高、同优先级区间更长、再按起点稳定排序。
pub(crate) fn arbitrate_edits(mut candidates: Vec<TextEdit>) -> Vec<TextEdit> {
    candidates.sort_by_key(|edit| {
        (
            std::cmp::Reverse(edit.priority),
            edit.start,
            std::cmp::Reverse(edit.len()),
        )
    });

    let mut accepted: Vec<TextEdit> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if accepted.iter().all(|edit| !edit.conflicts(&candidate)) {
            accepted.push(candidate);
        }
    }
    accepted.sort_by_key(|edit| (edit.start, edit.end));
    accepted
}

/// 在原文上应用已仲裁的非重叠编辑。
pub(crate) fn apply_edits(text: &str, edits: &[TextEdit]) -> Result<String, String> {
    let mut ordered = edits.to_vec();
    ordered.sort_by_key(|edit| (edit.start, edit.end));

    for edit in &ordered {
        if edit.end > text.len()
            || edit.start > edit.end
            || !text.is_char_boundary(edit.start)
            || !text.is_char_boundary(edit.end)
        {
            return Err(format!("invalid edit range: {}..{}", edit.start, edit.end));
        }
    }
    if ordered.windows(2).any(|pair| pair[0].conflicts(&pair[1])) {
        return Err("overlapping edits must be arbitrated before application".to_string());
    }

    let mut output = text.to_string();
    for edit in ordered.into_iter().rev() {
        output.replace_range(edit.start..edit.end, &edit.replacement);
    }
    Ok(output)
}

fn selection_enabled(selection: &RuleSelection, key: &str) -> bool {
    match selection {
        RuleSelection::All => true,
        RuleSelection::Defaults => super::registry::enabled_defaults()
            .iter()
            .any(|item| item == key),
        RuleSelection::Only { keys } => keys.iter().any(|item| item == key),
        RuleSelection::None => false,
    }
}

fn editable_line_ranges(text: &str, spans: &[TextSpan]) -> Vec<(usize, usize)> {
    let opaque: Vec<(usize, usize)> = spans
        .iter()
        .filter(|span| {
            span.priority == SpanPriority::OpaqueStructure || span.kind == SpanKind::ChemicalFormula
        })
        .map(|span| (span.start, span.end))
        .collect();
    let mut ranges = Vec::new();
    let mut line_start = 0usize;
    for line in text.split_inclusive('\n') {
        let line_end = line_start + line.len();
        let content_end = line_end.saturating_sub(usize::from(line.ends_with('\n')));
        let mut cursor = line_start;
        for &(start, end) in opaque.iter().filter(|&&(start, _)| start < content_end) {
            if end <= line_start || start >= content_end {
                continue;
            }
            let start = start.max(line_start);
            if cursor < start {
                ranges.push((cursor, start));
            }
            cursor = cursor.max(end.min(content_end));
        }
        if cursor < content_end {
            ranges.push((cursor, content_end));
        }
        line_start = line_end;
    }
    ranges
}

/// 在可编辑文本区间内按规则生成并应用 TextEdit。
///
/// 清洗、标点规范化和名词规范化阶段均在这里处理。这些规则不应改写结构/语义
/// span，因此每个编辑都限定在单行可编辑区间内；结构边界规则仍由 pipeline
/// 的内部保护层负责，避免改变既有边界空格语义。跨行的连续空行规则由
/// `apply_blank_line_cleanup` 单独处理。
/// 在可编辑文本区间内按规则生成并应用 TextEdit。
///
/// 覆盖标点规范化和名词规范化阶段。这些规则不应改写结构/语义 span，因此
/// 编辑限定在单行可编辑区间内；span 只扫描一次，同区间内的规则按
/// `execution_rules()` 顺序在片段内串行执行（等价于迁移前“每条规则全文
/// 重扫并应用”的语义，因为规则均为行内纯函数且编辑不跨区间），
/// 避免规则数量增长带来的 O(rules × 全文扫描) 开销。
pub(crate) fn apply_editable_rules(
    text: &str,
    selection: &RuleSelection,
    mut recorder: Option<&mut HitRecorder>,
) -> Result<String, String> {
    let rules: Vec<&super::registry::RuleDef> = execution_rules()
        .into_iter()
        .filter(|rule| {
            EDITABLE_PHASES.contains(&rule.phase)
                && rule.key() != super::registry::keys::CLEANUP_LIMIT_BLANK_LINES
                && selection_enabled(selection, rule.key())
        })
        .collect();
    if rules.is_empty() {
        return Ok(text.to_string());
    }

    let spans = scan_editable_protection_spans(text);
    let edits: Vec<TextEdit> = editable_line_ranges(text, &spans)
        .into_iter()
        .filter_map(|(start, end)| {
            let original = &text[start..end];
            let mut fragment = original.to_string();
            for rule in &rules {
                let next = (rule.apply)(&fragment);
                if let Some(rec) = recorder.as_deref_mut() {
                    if next != fragment {
                        rec.record_fragment_change(rule.key(), &fragment, &next);
                    }
                }
                fragment = next;
            }
            (fragment != original).then(|| {
                TextEdit::new(text, start, end, fragment, EditPriority::Editable)
                    .expect("editable line range must be valid")
            })
        })
        .collect();
    apply_edits(text, &arbitrate_edits(edits))
}

/// 在结构 span 之外限制连续空行；每个普通文本空行 run 保留一个空行。
///
/// 该规则必须跨行处理，不能复用普通的逐行规则循环。与 Markdown、代码、
/// LaTeX 或 HTML 结构重叠的行完全跳过，优先保证结构不被破坏。
pub(crate) fn apply_blank_line_cleanup(
    text: &str,
    selection: &RuleSelection,
    mut recorder: Option<&mut HitRecorder>,
) -> Result<String, String> {
    let key = super::registry::keys::CLEANUP_LIMIT_BLANK_LINES;
    if !selection_enabled(selection, key) {
        return Ok(text.to_string());
    }

    let spans = scan_all_spans(text);
    let opaque: Vec<(usize, usize)> = spans
        .iter()
        .filter(|span| {
            span.priority == SpanPriority::OpaqueStructure || span.kind == SpanKind::ChemicalFormula
        })
        .map(|span| (span.start, span.end))
        .collect();

    let mut edits = Vec::new();
    let mut line_start = 0usize;
    let mut blank_run: Vec<(usize, usize)> = Vec::new();
    for line in text.split_inclusive('\n') {
        let line_end = line_start + line.len();
        let content_end = line_end.saturating_sub(usize::from(line.ends_with('\n')));
        let is_blank = text[line_start..content_end].trim().is_empty();
        let protected = opaque
            .iter()
            .any(|&(start, end)| start < line_end && line_start < end);
        if is_blank && !protected {
            blank_run.push((line_start, line_end));
        } else {
            if blank_run.len() > 1 {
                if let Some(rec) = recorder.as_deref_mut() {
                    rec.record_rule(key, 1);
                }
            }
            for &(start, end) in blank_run.iter().skip(1) {
                edits.push(TextEdit::new(text, start, end, "", EditPriority::Editable)?);
            }
            blank_run.clear();
        }
        line_start = line_end;
    }
    if blank_run.len() > 1 {
        if let Some(rec) = recorder.as_deref_mut() {
            rec.record_rule(key, 1);
        }
    }
    for &(start, end) in blank_run.iter().skip(1) {
        edits.push(TextEdit::new(text, start, end, "", EditPriority::Editable)?);
    }
    apply_edits(text, &arbitrate_edits(edits))
}

/// 在受保护文本上按行应用结构边界、文本边界与 FinalCleanup 阶段规则（TextEdit 形式）。
///
/// 调用时机：保护占位符就位之后、行内占位符补空格之前。规则按
/// `execution_rules()` 的全局顺序逐条应用（StructureBoundary → TextBoundary →
/// FinalCleanup，同阶段保持注册表顺序），与迁移前保护层行循环的执行顺序一致。
/// 占位符文本不含会被这些规则改写的边界，整行占位符与空行直接跳过，
/// 其余行作为单一可编辑区间生成编辑。
pub(crate) fn apply_protected_text_rules(
    text: &str,
    selection: &RuleSelection,
    mut recorder: Option<&mut HitRecorder>,
) -> Result<String, String> {
    let rules: Vec<&super::registry::RuleDef> = execution_rules()
        .into_iter()
        .filter(|rule| {
            PROTECTED_TEXT_PHASES.contains(&rule.phase) && selection_enabled(selection, rule.key())
        })
        .collect();
    if rules.is_empty() {
        return Ok(text.to_string());
    }

    let mut current = text.to_string();
    for rule in rules {
        let mut cursor = 0usize;
        let mut edits = Vec::new();
        for line in current.split('\n') {
            let start = cursor;
            let end = cursor + line.len();
            cursor = end + 1;
            if line.trim().is_empty() || super::protection::is_placeholder_line(line) {
                continue;
            }
            let replacement = (rule.apply)(line);
            if replacement != line {
                if let Some(rec) = recorder.as_deref_mut() {
                    rec.record_fragment_change(rule.key(), line, &replacement);
                }
                edits.push(
                    TextEdit::new(&current, start, end, replacement, EditPriority::Editable)
                        .expect("whole-line range must be a valid edit"),
                );
            }
        }
        current = apply_edits(&current, &arbitrate_edits(edits))?;
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::super::model::RuleSelection;
    use super::{
        apply_edits, apply_protected_text_rules, arbitrate_edits, plan_semantic_boundary_edits,
        EditPriority, TextEdit,
    };

    fn only(key: &str) -> RuleSelection {
        RuleSelection::Only {
            keys: vec![key.to_string()],
        }
    }

    fn edit(
        text: &str,
        start: usize,
        end: usize,
        replacement: &str,
        priority: EditPriority,
    ) -> TextEdit {
        TextEdit::new(text, start, end, replacement, priority).unwrap()
    }

    #[test]
    fn rejects_invalid_and_non_char_boundary_ranges() {
        assert!(TextEdit::new("中文", 0, 1, "x", EditPriority::Editable).is_err());
        assert!(TextEdit::new("abc", 3, 2, "x", EditPriority::Editable).is_err());
        assert!(TextEdit::new("abc", 0, 4, "x", EditPriority::Editable).is_err());
    }

    #[test]
    fn opaque_edit_wins_over_inner_semantic_edit() {
        let text = "代码10μm继续";
        let edits = arbitrate_edits(vec![
            edit(text, 6, 10, "10 μm", EditPriority::SemanticAtomic),
            edit(
                text,
                0,
                text.len(),
                "代码10μm继续",
                EditPriority::OpaqueStructure,
            ),
        ]);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].priority, EditPriority::OpaqueStructure);
    }

    #[test]
    fn longer_same_priority_edit_wins() {
        let text = "abcdef";
        let edits = arbitrate_edits(vec![
            edit(text, 0, 3, "left", EditPriority::SemanticAtomic),
            edit(text, 0, 5, "long", EditPriority::SemanticAtomic),
        ]);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].replacement, "long");
    }

    #[test]
    fn non_overlapping_edits_apply_from_right_to_left() {
        let text = "中文abc数字";
        let edits = vec![
            edit(text, 0, 6, "文本", EditPriority::Editable),
            edit(text, 9, 15, "数字", EditPriority::Editable),
        ];
        assert_eq!(apply_edits(text, &edits).unwrap(), "文本abc数字");
    }

    #[test]
    fn overlapping_edits_are_rejected_before_application() {
        let text = "abcdef";
        let edits = vec![
            edit(text, 0, 3, "x", EditPriority::Editable),
            edit(text, 2, 5, "y", EditPriority::Editable),
        ];
        assert!(apply_edits(text, &edits).is_err());
    }

    #[test]
    fn semantic_plan_formats_units_and_math_boundaries_without_touching_code() {
        let text = "样品10μm且计算∂f/∂x很重要，代码`10μm $x$`继续";
        let edits = plan_semantic_boundary_edits(text);
        let output = apply_edits(text, &edits).unwrap();
        // 单位/数学/文本边界 + inline placeholder 边缘补空格；行内代码内部不动。
        assert_eq!(
            output,
            "样品 10 μm 且计算 ∂f/∂x 很重要，代码 `10μm $x$` 继续"
        );
    }

    #[test]
    fn semantic_plan_formats_temperature_and_text_boundaries() {
        let text = "样品25°C保存，4℃冷藏";
        let output = apply_edits(text, &plan_semantic_boundary_edits(text)).unwrap();
        // ASCII 温标：Han↔Digit 与 Latin↔Han 边界插空；Unicode 温标符号
        // （℃）经边缘处理与后续汉字之间插空——与生产管线行为一致。
        assert_eq!(output, "样品 25°C 保存，4℃ 冷藏");
    }

    /// FinalCleanup 迁移回归：全角标点两侧空格按行移除，多行各自独立生效。
    #[test]
    fn final_cleanup_removes_spaces_around_fullwidth_punct_per_line() {
        let selection = only(super::super::registry::keys::SPACING_NO_SPACE_AROUND_FW_PUNCT);
        let text = "你好， 世界！ 继续\n第二行 ：测试\n英文 line stays";
        let output = apply_protected_text_rules(text, &selection, None).unwrap();
        assert_eq!(output, "你好，世界！继续\n第二行：测试\n英文 line stays");
    }

    /// 幂等性：清理结果再跑一次不再变化。
    #[test]
    fn final_cleanup_is_idempotent() {
        let selection = only(super::super::registry::keys::SPACING_NO_SPACE_AROUND_FW_PUNCT);
        let text = "你好， 世界 ！ 继续";
        let once = apply_protected_text_rules(text, &selection, None).unwrap();
        let twice = apply_protected_text_rules(&once, &selection, None).unwrap();
        assert_eq!(once, twice);
    }

    /// 规则选择为 None 时清理必须完全不生效。
    #[test]
    fn final_cleanup_respects_selection_none() {
        let text = "你好， 世界";
        let output = apply_protected_text_rules(text, &RuleSelection::None, None).unwrap();
        assert_eq!(output, text);
    }

    /// 文本边界规则同样经 `apply_protected_text_rules` 生效（受保护文本路径）。
    #[test]
    fn text_boundary_rules_apply_via_protected_text_path() {
        let selection = only(super::super::registry::keys::SPACING_CJK_LATIN);
        let output = apply_protected_text_rules("在GitHub上发布", &selection, None).unwrap();
        assert_eq!(output, "在 GitHub 上发布");
    }

    /// 结构边界规则（直角引号）同样经受保护文本路径生效。
    #[test]
    fn structure_boundary_rules_apply_via_protected_text_path() {
        let selection = only(super::super::registry::keys::PUNCT_CORNER_QUOTES);
        let output = apply_protected_text_rules("说“你好”", &selection, None).unwrap();
        assert_eq!(output, "说「你好」");
    }
}
