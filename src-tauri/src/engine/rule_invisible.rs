// engine/rule_invisible.rs
// =============================================================================
// 不可见噪声字符清理与不可断空格归一化规则。
//
// - `invisible_chars`（`cleanup.invisible-chars`）：
//   删除常见零宽/不可见噪声字符（U+200B / U+2060 / U+FEFF / U+00AD），
//   对 ZWNJ（U+200C）与 ZWJ（U+200D）采用严格条件删除：
//   1. 所在 grapheme 含 emoji 特征（Extended_Pictographic / VS16 / 肤色修饰符 /
//      区域指示符 / tag / keycap）时一律保留，绝不破坏 emoji ZWJ 序列；
//   2. 仅当左右邻接基字符（或段首/段尾）均属于 {Han、CJK 标点、ASCII 字母数字标点、
//      空白} 时删除，从而保留波斯语 ZWNJ、天城文 ZWJ 等脚本内语义连接符。
//   不处理 NBSP/NNBSP/Figure Space、全角空格、双向控制符与 C0/C1 控制字符。
//
// - `nbsp_to_space`（`cleanup.nbsp-to-space`）：
//   将 U+00A0（NBSP）、U+202F（NNBSP）、U+2007（FIGURE SPACE）归一为普通 ASCII 空格。
// =============================================================================

use super::unicode_boundaries::{units, BoundaryStrategy, ScriptClass};

/// 无条件删除的不可见噪声字符。
fn is_unconditional_invisible_noise(ch: char) -> bool {
    matches!(ch, '\u{200B}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}')
}

/// 需要上下文保护的零宽连接符。
fn is_conditional_joiner(ch: char) -> bool {
    matches!(ch, '\u{200C}' | '\u{200D}')
}

/// 保守识别可能参与 emoji 序列的字符，避免误删 emoji ZWJ 序列中的 U+200D。
fn is_emoji_sequence_marker(ch: char) -> bool {
    let u = ch as u32;
    matches!(
        u,
        0x00A9
            | 0x00AE
            | 0x203C
            | 0x2049
            | 0x20E3
            | 0x2122
            | 0x2139
            | 0x2194..=0x2199
            | 0x21A9..=0x21AA
            | 0x2300..=0x23FF
            | 0x25AA..=0x25AB
            | 0x25B6
            | 0x25C0
            | 0x25FB..=0x25FE
            | 0x2600..=0x27BF
            | 0x2934..=0x2935
            | 0x2B00..=0x2BFF
            | 0x3030
            | 0x303D
            | 0x3297
            | 0x3299
            | 0xFE0F
            | 0x1F000..=0x1FAFF
            | 0xE0020..=0xE007F
    )
}

fn grapheme_has_emoji_marker(grapheme: &str) -> bool {
    grapheme.chars().any(is_emoji_sequence_marker)
}

fn is_cjk_punct(ch: char) -> bool {
    let u = ch as u32;
    matches!(
        u,
        0x3000..=0x303F | 0xFF01..=0xFF0F | 0xFF1A..=0xFF20 | 0xFF3B..=0xFF40 | 0xFF5B..=0xFF65 | 0x2014 | 0x2018..=0x201F | 0x2026
    )
}

fn is_han_scalar(ch: char) -> bool {
    let u = ch as u32;
    matches!(
        u,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF
    )
}

/// 判断一个标量是否属于允许删除其邻接 ZWNJ/ZWJ 的安全上下文。
fn is_safe_joiner_neighbor_scalar(ch: char) -> bool {
    is_han_scalar(ch)
        || is_cjk_punct(ch)
        || ch.is_ascii_alphanumeric()
        || ch.is_ascii_punctuation()
        || ch.is_whitespace()
}

/// 判断一个 grapheme 的基字符是否属于允许删除其邻接 ZWNJ/ZWJ 的安全上下文。
fn is_safe_joiner_neighbor_grapheme(grapheme: &str, script: ScriptClass) -> bool {
    if grapheme_has_emoji_marker(grapheme) {
        return false;
    }
    if script == ScriptClass::Han {
        return true;
    }
    let Some(base) = grapheme
        .chars()
        .find(|&c| !is_unconditional_invisible_noise(c) && !is_conditional_joiner(c))
    else {
        return true;
    };
    is_safe_joiner_neighbor_scalar(base)
}

/// 清理不可见噪声字符（`cleanup.invisible-chars`）。
pub fn invisible_chars(text: &str) -> String {
    if !text
        .chars()
        .any(|c| is_unconditional_invisible_noise(c) || is_conditional_joiner(c))
    {
        return text.to_string();
    }

    let clusters = units(text, BoundaryStrategy::Graphemes);
    let mut out = String::with_capacity(text.len());

    for (idx, unit) in clusters.iter().enumerate() {
        let g = unit.text;
        let has_noise = g
            .chars()
            .any(|c| is_unconditional_invisible_noise(c) || is_conditional_joiner(c));
        if !has_noise {
            out.push_str(g);
            continue;
        }

        let emoji_protected = grapheme_has_emoji_marker(g);
        let prev_safe = idx == 0
            || is_safe_joiner_neighbor_grapheme(clusters[idx - 1].text, clusters[idx - 1].script);
        let next_safe = idx + 1 >= clusters.len()
            || is_safe_joiner_neighbor_grapheme(clusters[idx + 1].text, clusters[idx + 1].script);

        let chars: Vec<char> = g.chars().collect();
        for (ci, &ch) in chars.iter().enumerate() {
            if is_unconditional_invisible_noise(ch) {
                continue;
            }
            if is_conditional_joiner(ch) {
                if emoji_protected {
                    out.push(ch);
                    continue;
                }
                let left_scalar = chars[..ci]
                    .iter()
                    .rev()
                    .copied()
                    .find(|&c| !is_unconditional_invisible_noise(c) && !is_conditional_joiner(c));
                let right_scalar = chars[ci + 1..]
                    .iter()
                    .copied()
                    .find(|&c| !is_unconditional_invisible_noise(c) && !is_conditional_joiner(c));

                let left_ok = match left_scalar {
                    Some(c) => is_safe_joiner_neighbor_scalar(c),
                    None => prev_safe,
                };
                let right_ok = match right_scalar {
                    Some(c) => is_safe_joiner_neighbor_scalar(c),
                    None => next_safe,
                };
                if left_ok && right_ok {
                    continue;
                }
            }
            out.push(ch);
        }
    }

    out
}

/// 将不可断空格（U+00A0 / U+202F / U+2007）归一为普通 ASCII 空格（`cleanup.nbsp-to-space`）。
pub fn nbsp_to_space(text: &str) -> String {
    if !text
        .chars()
        .any(|c| matches!(c, '\u{00A0}' | '\u{202F}' | '\u{2007}'))
    {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{00A0}' | '\u{202F}' | '\u{2007}' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_unconditional_invisible_chars() {
        assert_eq!(
            invisible_chars("复\u{200B}制\u{2060}文\u{FEFF}本\u{00AD}测试"),
            "复制文本测试"
        );
    }

    #[test]
    fn removes_joiners_in_cjk_and_ascii_context() {
        assert_eq!(invisible_chars("中\u{200C}文\u{200D}测试"), "中文测试");
        assert_eq!(invisible_chars("foo\u{200C}bar\u{200D}baz"), "foobarbaz");
        assert_eq!(invisible_chars("\u{200D}开头\u{200C}"), "开头");
    }

    #[test]
    fn preserves_emoji_zwj_sequences_byte_for_byte() {
        let emojis = [
            "👨‍👩‍👧",
            "👨‍👩‍👧‍👦",
            "🏳️‍🌈",
            "👩🏽‍💻",
            "❤️‍🔥",
            "🏴󠁧󠁢󠁥󠁮󠁧󠁿",
        ];
        for emoji in emojis {
            assert_eq!(invisible_chars(emoji), emoji, "emoji altered: {emoji}");
            let surrounded = format!("中文{emoji}测试");
            assert_eq!(invisible_chars(&surrounded), surrounded);
        }
    }

    #[test]
    fn preserves_persian_zwnj_and_devanagari_zwj() {
        let persian = "می\u{200C}خواهم";
        assert_eq!(invisible_chars(persian), persian);
        let devanagari = "क्\u{200D}ष";
        assert_eq!(invisible_chars(devanagari), devanagari);
    }

    #[test]
    fn preserves_nbsp_fullwidth_space_and_bidi_controls() {
        let samples = [
            "10\u{00A0}km",
            "窄\u{202F}空格",
            "数字\u{2007}空格",
            "全角\u{3000}空格",
            "方向\u{200E}\u{200F}\u{202A}\u{2066}保留",
            "数学\u{2061}\u{2062}\u{034F}保留",
        ];
        for sample in samples {
            assert_eq!(invisible_chars(sample), sample);
        }
    }

    #[test]
    fn nbsp_to_space_normalizes_non_breaking_spaces_only() {
        assert_eq!(nbsp_to_space("10\u{00A0}km"), "10 km");
        assert_eq!(nbsp_to_space("a\u{202F}b\u{2007}c"), "a b c");
        assert_eq!(nbsp_to_space("全角\u{3000}空格\t保留"), "全角\u{3000}空格\t保留");
        assert_eq!(nbsp_to_space("零宽\u{200B}不碰"), "零宽\u{200B}不碰");
    }
}
