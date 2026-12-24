//! 语义 span 扫描（化学式、测量单位、温度、科学单位与数学表达式）。

use super::super::semantic_tokens::scan_math_expressions;
use super::super::tokenizer::detect_chemical_formulas;
use super::super::unit_lexicon::scan_measurements;
use super::arbitrate::{arbitrate_spans, SpanKind, TextSpan};

/// 将现有化学式、单位和数学扫描结果汇总为统一语义 span。
///
/// 结构保护 span 尚未接入这里；后续 Markdown scanner 可将结构 span 与本结果
/// 合并后再次调用 `arbitrate_spans`，从而让结构自动覆盖内部语义 token。
pub(crate) fn scan_semantic_spans(text: &str) -> Vec<TextSpan> {
    let mut spans = Vec::new();
    for (start, end) in detect_chemical_formulas(text) {
        if let Some(span) = TextSpan::new(start, end, SpanKind::ChemicalFormula) {
            spans.push(span);
        }
    }
    for measurement in scan_measurements(text) {
        let kind = if measurement
            .unit_start
            .checked_sub(measurement.number_end)
            .is_some_and(|_| {
                matches!(
                    &text[measurement.unit_start..measurement.end],
                    "℃" | "℉" | "°C" | "°F"
                )
            }) {
            SpanKind::Temperature
        } else if text[measurement.unit_start..measurement.end]
            .chars()
            .any(|ch| matches!(ch, '·' | '⋅' | '⁰'..='⁹' | '₀'..='₉' | '⁺' | '⁻'))
        {
            SpanKind::ScientificUnit
        } else {
            SpanKind::Measurement
        };
        if let Some(span) = TextSpan::new(measurement.start, measurement.end, kind) {
            spans.push(span);
        }
    }
    for (start, end) in scan_math_expressions(text) {
        if let Some(span) = TextSpan::new(start, end, SpanKind::MathExpression) {
            spans.push(span);
        }
    }
    arbitrate_spans(spans)
}
