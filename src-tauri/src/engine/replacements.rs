// engine/replacements.rs
// =============================================================================
// 请求层自定义替换（span 保护前执行，跳过不透明结构与化学式区间）。
// =============================================================================

use super::model::ReplacementPair;
use super::outcome::HitRecorder;
use super::pipeline::opaque_ranges;

/// 应用自定义字面量替换（有序、仅 active 项）。
///
/// 替换在 span 保护前执行，但先扫描当前文本中的不透明结构，
/// 只改写可编辑区间；因此不会改写 Markdown 链接、URL、代码、公式或化学式内部。
/// `from` 为字面量字符串（非正则），按向量顺序依次应用。空 `from` 项被安全跳过。
pub(super) fn apply_replacements(
    text: &str,
    replacements: &[ReplacementPair],
    mut recorder: Option<&mut HitRecorder>,
) -> String {
    let mut out = text.to_string();
    for pair in replacements {
        if !pair.active || pair.from.is_empty() {
            continue;
        }
        let protected_ranges = opaque_ranges(&out);
        let mut next = String::with_capacity(out.len());
        let mut cursor = 0usize;
        let mut hits = 0u32;
        while let Some(relative_start) = out[cursor..].find(&pair.from) {
            let start = cursor + relative_start;
            let end = start + pair.from.len();
            let overlaps_protected =
                protected_ranges
                    .iter()
                    .any(|&(protected_start, protected_end)| {
                        start < protected_end && protected_start < end
                    });
            if overlaps_protected {
                next.push_str(&out[cursor..end]);
            } else {
                next.push_str(&out[cursor..start]);
                next.push_str(&pair.to);
                if pair.from != pair.to {
                    hits = hits.saturating_add(1);
                }
            }
            cursor = end;
        }
        if let Some(rec) = recorder.as_deref_mut() {
            rec.record_replacements(hits);
        }
        next.push_str(&out[cursor..]);
        out = next;
    }
    out
}
