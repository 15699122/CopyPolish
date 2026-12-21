// engine/rule_controls.rs
// =============================================================================
// 双向控制符与 C0/C1 控制字符清洗规则（均默认关闭）。
//
// - `bidi_controls`（`cleanup.bidi-controls`）：
//   删除 U+200E / U+200F / U+061C / U+202A–U+202E / U+2066–U+2069；
//   若同一行内包含强 RTL 字母（希伯来语、阿拉伯语等），该行所有双向控制符保留。
//
// - `control_chars`（`cleanup.control-chars`）：
//   将 U+000B (VT)、U+000C (FF)、U+0085 (NEL) 转为 ASCII 空格，
//   删除其余 C0（除 \t、\n）、U+007F (DEL) 与 C1（U+0080–U+009F）控制字符。
// =============================================================================

/// 是否为双向格式化控制符。
fn is_bidi_control(ch: char) -> bool {
    matches!(
        ch as u32,
        0x200E | 0x200F | 0x061C | 0x202A..=0x202E | 0x2066..=0x2069
    )
}

/// 是否为强 RTL 字母（希伯来语、阿拉伯语、叙利亚语、提那语、NKo 等）。
fn is_strong_rtl_letter(ch: char) -> bool {
    if is_bidi_control(ch) {
        return false;
    }
    matches!(
        ch as u32,
        0x0590..=0x05FF
            | 0x0600..=0x08FF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFC
            | 0x10800..=0x10FFF
            | 0x1E800..=0x1EFFF
    )
}

/// 是否为需要处理的 C0/DEL/C1 控制字符（排除 `\t` 与 `\n`）。
fn is_removable_or_space_control(ch: char) -> bool {
    let u = ch as u32;
    (u <= 0x001F && ch != '\t' && ch != '\n') || u == 0x007F || (0x0080..=0x009F).contains(&u)
}

/// 是否为应转为单个 ASCII 空格的垂直空白/行分隔控制符（VT / FF / NEL）。
fn is_control_to_space(ch: char) -> bool {
    matches!(ch, '\u{000B}' | '\u{000C}' | '\u{0085}')
}

/// 清理双向控制符（`cleanup.bidi-controls`）。
pub fn bidi_controls(text: &str) -> String {
    if !text.chars().any(is_bidi_control) {
        return text.to_string();
    }

    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if !line.chars().any(is_bidi_control) || line.chars().any(is_strong_rtl_letter) {
            out.push_str(line);
            continue;
        }
        for ch in line.chars() {
            if !is_bidi_control(ch) {
                out.push(ch);
            }
        }
    }
    out
}

/// 清理控制字符（`cleanup.control-chars`）。
pub fn control_chars(text: &str) -> String {
    if !text.chars().any(is_removable_or_space_control) {
        return text.to_string();
    }

    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if is_control_to_space(ch) {
            out.push(' ');
        } else if !is_removable_or_space_control(ch) {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bidi_controls_removes_all_targets_on_cjk_or_latin_lines() {
        let targets = [
            '\u{200E}', '\u{200F}', '\u{061C}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ];
        for ch in targets {
            let input = format!("价格{ch}12元");
            assert_eq!(
                bidi_controls(&input),
                "价格12元",
                "char U+{:04X}",
                ch as u32
            );
        }
        assert_eq!(bidi_controls("价格\u{202E}12\u{202C}元"), "价格12元");
    }

    #[test]
    fn bidi_controls_preserves_lines_with_strong_rtl_letters() {
        let hebrew = "שלום \u{200E}123\u{200F}";
        assert_eq!(bidi_controls(hebrew), hebrew);
        let arabic = "مرحبا \u{2067}عالم\u{2069}";
        assert_eq!(bidi_controls(arabic), arabic);
        let mixed = format!("{arabic}\n中文\u{202E}12\u{202C}元");
        assert_eq!(bidi_controls(&mixed), format!("{arabic}\n中文12元"));
    }

    #[test]
    fn control_chars_converts_vt_ff_nel_to_space_and_deletes_others() {
        assert_eq!(control_chars("a\u{000B}b\u{000C}c\u{0085}d"), "a b c d");
        for u in (0x00u32..=0x1F)
            .chain(std::iter::once(0x7F))
            .chain(0x80u32..=0x9F)
        {
            let ch = char::from_u32(u).unwrap();
            if ch == '\t' || ch == '\n' {
                assert_eq!(control_chars(&format!("a{ch}b")), format!("a{ch}b"));
            } else if is_control_to_space(ch) {
                assert_eq!(control_chars(&format!("a{ch}b")), "a b");
            } else {
                assert_eq!(control_chars(&format!("a{ch}b")), "ab", "char U+{u:04X}");
            }
        }
    }

    #[test]
    fn fast_path_returns_unchanged_text() {
        let clean = "正常中文与 English 文本\t123\n下一行。";
        assert_eq!(bidi_controls(clean), clean);
        assert_eq!(control_chars(clean), clean);
    }

    #[test]
    fn ignores_non_target_separators_and_private_use() {
        let sample = "行\u{2028}段\u{2029}私\u{E000}\u{E001}\u{00A0}\u{200B}\u{3000}";
        assert_eq!(bidi_controls(sample), sample);
        assert_eq!(control_chars(sample), sample);
    }
}
