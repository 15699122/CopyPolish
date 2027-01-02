//! 扩展 Markdown / Obsidian 语法结构保护扫描：
//! - Obsidian 双链与嵌入：`[[...]]` / `![[...]]`
//! - Markdown 脚注：行内引用 `[^id]` 与行首定义前缀 `[^id]:`（仅保护标记本身）
//! - Markdown / Obsidian Callout 块头：`> [!TYPE]` / `> [!TYPE]+` / `> [!TYPE]-`（仅保护标记本身）

use super::arbitrate::{SpanKind, TextSpan};

fn is_escaped_at(bytes: &[u8], pos: usize) -> bool {
    let mut slashes = 0usize;
    let mut idx = pos;
    while idx > 0 && bytes[idx - 1] == b'\\' {
        slashes += 1;
        idx -= 1;
    }
    slashes % 2 == 1
}

fn is_footnote_id_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

fn is_callout_type_byte(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'-' || byte == b'_'
}

/// 扫描 Obsidian 双链与嵌入（`[[目标]]`、`[[目标#标题]]`、`[[目标#^block]]`、`[[目标|别名]]`、`![[嵌入]]`）。
/// 不跨行匹配，不匹配空双链 `[[]]` 或反斜杠转义后的 `\[[...]]`。
pub(super) fn scan_obsidian_wikilink_spans(text: &str, output: &mut Vec<TextSpan>) {
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    while cursor + 3 < bytes.len() {
        let Some(relative) = text[cursor..].find("[[") else {
            break;
        };
        let open = cursor + relative;
        if is_escaped_at(bytes, open) {
            cursor = open + 2;
            continue;
        }
        let start = if open > 0 && bytes[open - 1] == b'!' && !is_escaped_at(bytes, open - 1) {
            open - 1
        } else {
            open
        };

        let mut scan = open + 2;
        let mut closed_end = None;
        let mut nested_open = None;
        while scan < bytes.len() && bytes[scan] != b'\n' {
            if bytes[scan] == b'\\' {
                scan = scan.saturating_add(2);
                continue;
            }
            if bytes[scan] == b'[' && bytes.get(scan + 1) == Some(&b'[') {
                nested_open = Some(scan);
                break;
            }
            if bytes[scan] == b']' && bytes.get(scan + 1) == Some(&b']') {
                if scan > open + 2 {
                    closed_end = Some(scan + 2);
                }
                break;
            }
            scan += 1;
        }

        if let Some(end) = closed_end {
            if let Some(span) = TextSpan::new(start, end, SpanKind::ObsidianWikilink) {
                output.push(span);
            }
            cursor = end;
        } else if let Some(inner) = nested_open {
            cursor = inner;
        } else {
            cursor = open + 2;
        }
    }
}

/// 扫描 Markdown 脚注：
/// - 行首脚注定义前缀 `[^id]:`（允许 0–3 空格缩进），仅保护 `[^id]:` 本身；
/// - 行内脚注引用 `[^id]`，仅保护 `[^id]` 本身（不吞掉后续中文或标点）。
pub(super) fn scan_markdown_footnote_spans(
    text: &str,
    lines: &[(usize, usize, &str)],
    output: &mut Vec<TextSpan>,
) {
    // 1. 行首定义前缀 `[^id]:`
    for &(line_start, _, line) in lines {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if indent > 3 || !trimmed.starts_with("[^") {
            continue;
        }
        let b = trimmed.as_bytes();
        let mut idx = 2usize;
        while idx < b.len() && is_footnote_id_byte(b[idx]) {
            idx += 1;
        }
        if idx > 2 && b.get(idx) == Some(&b']') && b.get(idx + 1) == Some(&b':') {
            let start = line_start + indent;
            let end = start + idx + 2;
            if let Some(span) = TextSpan::new(start, end, SpanKind::MarkdownFootnote) {
                output.push(span);
            }
        }
    }

    // 2. 行内脚注引用 `[^id]`
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    while cursor + 3 < bytes.len() {
        let Some(relative) = text[cursor..].find("[^") else {
            break;
        };
        let open = cursor + relative;
        if is_escaped_at(bytes, open) {
            cursor = open + 2;
            continue;
        }
        let mut idx = open + 2;
        while idx < bytes.len() && is_footnote_id_byte(bytes[idx]) {
            idx += 1;
        }
        if idx > open + 2 && bytes.get(idx) == Some(&b']') {
            let next = bytes.get(idx + 1).copied();
            // 排除 Markdown 链接 `[^x](url)` / `[^x][ref]`；定义前缀 `[^x]:` 已由上面产出更长 span。
            if !matches!(next, Some(b'(') | Some(b'[') | Some(b':')) {
                if let Some(span) = TextSpan::new(open, idx + 1, SpanKind::MarkdownFootnote) {
                    output.push(span);
                }
            }
            cursor = idx + 1;
        } else {
            cursor = open + 2;
        }
    }
}

/// 扫描 Markdown / Obsidian Callout 块头标记（如 `> [!NOTE]`、`> [!warning]+`、`> [!tip]-`）。
/// 仅保护 `[!TYPE]` 及紧随的折叠符号 `+`/`-`，允许其后的自定义标题与引用正文正常排版。
pub(super) fn scan_markdown_callout_spans(
    lines: &[(usize, usize, &str)],
    output: &mut Vec<TextSpan>,
) {
    for &(line_start, _, line) in lines {
        let bytes = line.as_bytes();
        let mut idx = 0usize;
        let mut saw_quote = false;

        loop {
            while idx < bytes.len() && matches!(bytes[idx], b' ' | b'\t') {
                idx += 1;
            }
            if idx < bytes.len() && bytes[idx] == b'>' {
                saw_quote = true;
                idx += 1;
            } else {
                break;
            }
        }
        if !saw_quote {
            continue;
        }
        if !line[idx..].starts_with("[!") {
            continue;
        }

        let marker_start = idx;
        let mut scan = idx + 2;
        while scan < bytes.len() && is_callout_type_byte(bytes[scan]) {
            scan += 1;
        }
        if scan == idx + 2 || bytes.get(scan) != Some(&b']') {
            continue;
        }
        let mut marker_end = scan + 1;
        if matches!(bytes.get(marker_end), Some(b'+') | Some(b'-')) {
            marker_end += 1;
        }
        // 标记后必须是行尾或空白字符，避免误伤 `> [!foo](url)` 等链接。
        if let Some(&after) = bytes.get(marker_end) {
            if !matches!(after, b' ' | b'\t' | b'\r') {
                continue;
            }
        }

        if let Some(span) = TextSpan::new(
            line_start + marker_start,
            line_start + marker_end,
            SpanKind::MarkdownCallout,
        ) {
            output.push(span);
        }
    }
}
