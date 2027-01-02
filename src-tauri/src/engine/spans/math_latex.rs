//! LaTeX 定界符、LaTeX command 与美元符号数学公式 span 扫描。

use super::arbitrate::{SpanKind, TextSpan};

/// 扫描反斜杠定界的 LaTeX 数学：`\(...\)` 与 `\[...\]`。
/// 这两类结构由旧保护层整体保留，span-aware 管线也必须将其视为不透明区域。
pub(super) fn scan_latex_delimited_spans(text: &str, output: &mut Vec<TextSpan>) {
    const DELIMITERS: [(&str, &str); 2] = [(r"\(", r"\)"), (r"\[", r"\]")];
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    let mut next_allowed = [0usize; DELIMITERS.len()];
    let mut disabled = [false; DELIMITERS.len()];

    while cursor < bytes.len() {
        let Some(relative_open) = text[cursor..].find('\\') else {
            break;
        };
        let start = cursor + relative_open;
        let Some(delimiter_index) = DELIMITERS
            .iter()
            .position(|(open, _)| text[start..].starts_with(open))
        else {
            cursor = start + 1;
            continue;
        };
        if disabled[delimiter_index] || start < next_allowed[delimiter_index] {
            cursor = start + 1;
            continue;
        }

        let (open, close) = DELIMITERS[delimiter_index];
        let content_start = start + open.len();
        let Some(relative_close) = text[content_start..].find(close) else {
            // 未闭合：仍保护开定界符本身（如 `\(`、`\[`），
            // 避免标点规则将其中的括号改写为全角而破坏结构。
            if let Some(span) = TextSpan::new(start, content_start, SpanKind::LatexMath) {
                output.push(span);
            }
            disabled[delimiter_index] = true;
            cursor = start + 1;
            continue;
        };
        let end = content_start + relative_close + close.len();
        if let Some(span) = TextSpan::new(start, end, SpanKind::LatexMath) {
            output.push(span);
        }
        // 每类定界符独立跳过已消费区间；另一类定界符仍可在其中被发现，
        // 与原先分别扫描两种 delimiter 的行为一致。
        next_allowed[delimiter_index] = end;
        cursor = start + 1;
    }
}

/// 扫描带参数的 LaTeX command（如 `\frac{a}{b}`、`\sqrt[3]{x}`）。
///
/// 生产保护层会整体保护这类 command；span-aware 管线必须保持相同的
/// 不透明边界，避免规则改写 command 内部或丢失其两侧边界空格。
pub(super) fn scan_latex_command_spans(text: &str, output: &mut Vec<TextSpan>) {
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let Some(relative) = text[cursor..].find('\\') else {
            break;
        };
        let start = cursor + relative;
        let mut index = start + 1;
        while index < bytes.len() && bytes[index].is_ascii_alphabetic() {
            index += 1;
        }
        if index == start + 1 {
            cursor = start + 1;
            continue;
        }
        if bytes.get(index) == Some(&b'*') {
            index += 1;
        }

        // 可选方括号参数。
        if bytes.get(index) == Some(&b'[') {
            let Some(end) = balanced_delimited_end(bytes, index, b'[', b']') else {
                cursor = index + 1;
                continue;
            };
            index = end + 1;
        }

        let mut group_count = 0usize;
        while bytes.get(index) == Some(&b'{') {
            let Some(end) = balanced_delimited_end(bytes, index, b'{', b'}') else {
                break;
            };
            index = end + 1;
            group_count += 1;
        }
        if group_count > 0 {
            if let Some(span) = TextSpan::new(start, index, SpanKind::LatexMath) {
                output.push(span);
            }
            cursor = index;
        } else {
            cursor = start + 1;
        }
    }
}

fn balanced_delimited_end(bytes: &[u8], start: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = start;
    while index < bytes.len() && bytes[index] != b'\n' {
        if bytes[index] == b'\\' {
            index = index.saturating_add(2);
            continue;
        }
        match bytes[index] {
            byte if byte == open => depth += 1,
            byte if byte == close => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

pub(super) fn scan_dollar_math_spans(text: &str, output: &mut Vec<TextSpan>) {
    let bytes = text.as_bytes();
    let mut cursor = 0;
    while cursor < bytes.len() {
        let Some(start) = find_next_unescaped_dollar(bytes, cursor, false) else {
            break;
        };
        // 与生产保护层保持一致：只有奇数个连续反斜杠才会转义美元符号；
        // 偶数反斜杠后的 `$x$` 仍是数学 span，但其边界不能按普通 inline
        // placeholder 处理，否则会在反斜杠与公式之间插入额外空格。
        let display = bytes.get(start + 1) == Some(&b'$');
        let delimiter_len = if display { 2 } else { 1 };
        if !display
            && bytes
                .get(start + 1)
                .is_none_or(|byte| byte.is_ascii_whitespace())
        {
            cursor = start + 1;
            continue;
        }
        let content_start = start + delimiter_len;
        let mut search = content_start;
        let mut close = None;
        while let Some(candidate) = find_next_unescaped_dollar(bytes, search, !display) {
            if (delimiter_len == 2 || bytes.get(candidate + 1) != Some(&b'$'))
                && (delimiter_len == 1 || bytes.get(candidate + 1) == Some(&b'$'))
                && (display
                    || (!bytes[candidate - 1].is_ascii_whitespace()
                        && !bytes.get(candidate + 1).is_some_and(u8::is_ascii_digit)
                        && !looks_like_currency_prose(&text[content_start..candidate])))
            {
                close = Some(candidate + delimiter_len);
                break;
            }
            search = candidate + 1;
        }
        if let Some(end) = close {
            if let Some(span) = TextSpan::new(start, end, SpanKind::LatexMath) {
                output.push(span);
            }
            cursor = end;
        } else {
            cursor = start + delimiter_len;
        }
    }
}

pub(super) fn find_next_unescaped_dollar(
    bytes: &[u8],
    start: usize,
    stop_at_newline: bool,
) -> Option<usize> {
    let mut slash_count = 0usize;
    for (index, &byte) in bytes.iter().enumerate().skip(start) {
        if byte == b'\\' {
            slash_count += 1;
            continue;
        }
        if stop_at_newline && byte == b'\n' {
            return None;
        }
        if byte == b'$' && slash_count.is_multiple_of(2) {
            return Some(index);
        }
        slash_count = 0;
    }
    None
}

/// 扫描 Typst 数学公式（与 LaTeX `$$...$$` / `$x$` 互补，避免误伤美元货币文本）：
/// 1. 多行单 `$` 块级公式：独立行或块边界的 `$\n...\n$`（不跨空行，未闭合不吞全文）；
/// 2. 单行带内侧空格的 Typst 展示公式：`$ expr $`（首尾均有空白、不含引号外 CJK、具备明确数学特征）。
pub(super) fn scan_typst_math_spans(
    text: &str,
    lines: &[(usize, usize, &str)],
    output: &mut Vec<TextSpan>,
) {
    // 1. 多行单 `$` 块级公式
    let mut line_idx = 0usize;
    while line_idx < lines.len() {
        let (start, _, line) = lines[line_idx];
        let trimmed = line.trim();
        if trimmed == "$" {
            let mut close_idx = None;
            for (candidate, &(_, _, content)) in lines.iter().enumerate().skip(line_idx + 1) {
                let c_trim = content.trim();
                if c_trim.is_empty() {
                    break;
                }
                if c_trim == "$" {
                    close_idx = Some(candidate);
                    break;
                }
            }
            if let Some(end_idx) = close_idx {
                let open_offset = line.find('$').unwrap_or(0);
                let close_line = lines[end_idx].2;
                let close_offset = close_line
                    .rfind('$')
                    .map(|p| p + 1)
                    .unwrap_or(close_line.len());
                let span_start = start + open_offset;
                let span_end = lines[end_idx].0 + close_offset;
                if let Some(span) = TextSpan::new(span_start, span_end, SpanKind::TypstMath) {
                    output.push(span);
                }
                line_idx = end_idx + 1;
                continue;
            }
        }
        line_idx += 1;
    }

    // 2. 单行带内侧空格的 Typst 展示公式 `$ expr $`
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let Some(start) = find_next_unescaped_dollar(bytes, cursor, false) else {
            break;
        };
        // 排除 `$$` 以及后方不是水平空白的普通行内公式/货币（如 `$100`、`$x$`）。
        if bytes.get(start + 1) == Some(&b'$')
            || !matches!(bytes.get(start + 1), Some(b' ') | Some(b'\t'))
        {
            cursor = start + 1;
            continue;
        }

        let mut search = start + 2;
        let mut matched_end = None;
        while let Some(candidate) = find_next_unescaped_dollar(bytes, search, true) {
            if bytes.get(candidate + 1) == Some(&b'$') {
                search = candidate + 2;
                continue;
            }
            if matches!(
                bytes.get(candidate.saturating_sub(1)),
                Some(b' ') | Some(b'\t')
            ) {
                let inner = text[start + 1..candidate].trim();
                if is_likely_typst_math_expr(inner) {
                    matched_end = Some(candidate + 1);
                }
                break;
            }
            search = candidate + 1;
        }

        if let Some(end) = matched_end {
            if let Some(span) = TextSpan::new(start, end, SpanKind::TypstMath) {
                output.push(span);
            }
            cursor = end;
        } else {
            cursor = start + 1;
        }
    }
}

fn is_likely_typst_math_expr(inner: &str) -> bool {
    if inner.is_empty() {
        return false;
    }
    let mut in_quotes = false;
    let mut prev_backslash = false;
    let mut has_math_signal = false;

    for ch in inner.chars() {
        if in_quotes {
            if ch == '"' && !prev_backslash {
                in_quotes = false;
            }
            prev_backslash = ch == '\\' && !prev_backslash;
            continue;
        }
        if ch == '"' {
            in_quotes = true;
            prev_backslash = false;
            continue;
        }
        // 引号外包含 CJK 汉字时极可能是两处美元符号夹杂的中文正文（如 `$ 100 和 $ 200`），拒绝误判。
        if matches!(ch, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}')
        {
            return false;
        }
        if matches!(
            ch,
            '=' | '+'
                | '^'
                | '_'
                | '<'
                | '>'
                | '/'
                | '*'
                | '~'
                | '|'
                | '\\'
                | '∑'
                | '∫'
                | '√'
                | '∞'
                | '±'
                | '×'
                | '÷'
                | '≤'
                | '≥'
                | '≠'
                | '≈'
                | '∈'
                | '⊂'
                | '∪'
                | '∩'
                | '→'
                | '⇒'
                | '∀'
                | '∃'
                | 'α'..='ω'
                | 'Α'..='Ω'
        ) {
            has_math_signal = true;
        }
    }

    if has_math_signal {
        return true;
    }

    const TYPST_FUNCTIONS: [&str; 12] = [
        "frac(", "sqrt(", "vec(", "mat(", "cases(", "hat(", "dot(", "bar(", "arrow(", "lim_",
        "sum_", "dif ",
    ];
    TYPST_FUNCTIONS.iter().any(|token| inner.contains(token))
}

/// 防止 `$100 ... $` 类美元金额与后续孤立 `$` 之间夹杂中文正文时被误判为行内公式。
fn looks_like_currency_prose(content: &str) -> bool {
    let starts_with_digit = content.as_bytes().first().is_some_and(u8::is_ascii_digit);
    if !starts_with_digit {
        return false;
    }
    let has_cjk = content.chars().any(|ch| {
        matches!(
            ch,
            '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
        )
    });
    if !has_cjk {
        return false;
    }
    !content.chars().any(|ch| {
        matches!(
            ch,
            '=' | '+' | '^' | '_' | '<' | '>' | '/' | '*' | '\\' | '∑' | '∫' | '√'
        )
    })
}
