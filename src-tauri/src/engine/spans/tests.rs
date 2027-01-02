use super::markdown::contains_ascii_case_insensitive;
use super::math_latex::find_next_unescaped_dollar;
use super::{
    arbitrate_spans, scan_all_spans, scan_editable_protection_spans, scan_semantic_spans,
    scan_structure_spans, SpanKind, SpanPriority, TextSpan,
};

#[test]
fn opaque_structure_wins_over_inner_semantic_span() {
    let spans = arbitrate_spans(vec![
        TextSpan::new(2, 7, SpanKind::Measurement).unwrap(),
        TextSpan::new(0, 12, SpanKind::InlineCode).unwrap(),
    ]);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].kind, SpanKind::InlineCode);
    assert_eq!(spans[0].priority, SpanPriority::OpaqueStructure);
}

#[test]
fn longer_same_priority_span_wins() {
    let spans = arbitrate_spans(vec![
        TextSpan::new(0, 5, SpanKind::MathExpression).unwrap(),
        TextSpan::new(0, 8, SpanKind::ScientificUnit).unwrap(),
    ]);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].end, 8);
}

#[test]
fn semantic_scanners_share_one_arbitration_result() {
    let spans = scan_semantic_spans("样品Fe²⁺厚度10μm且计算∂f/∂x");
    let kinds: Vec<SpanKind> = spans.iter().map(|span| span.kind).collect();
    assert_eq!(
        kinds,
        vec![
            SpanKind::ChemicalFormula,
            SpanKind::Measurement,
            SpanKind::MathExpression
        ]
    );
    assert!(spans.windows(2).all(|pair| pair[0].end <= pair[1].start));
}

#[test]
fn editable_protection_scan_excludes_editable_semantic_spans() {
    let text = "样品Fe²⁺厚度10μm且计算$x$，代码`GitHub`";
    let spans = scan_editable_protection_spans(text);
    let kinds: Vec<SpanKind> = spans.iter().map(|span| span.kind).collect();

    assert!(kinds.contains(&SpanKind::ChemicalFormula));
    assert!(kinds.contains(&SpanKind::InlineCode));
    assert!(!kinds.contains(&SpanKind::Measurement));
    assert!(!kinds.contains(&SpanKind::MathExpression));
    assert!(spans.windows(2).all(|pair| pair[0].end <= pair[1].start));
}

#[test]
fn invalid_empty_span_is_rejected() {
    assert!(TextSpan::new(4, 4, SpanKind::EditableText).is_none());
    assert!(TextSpan::new(8, 3, SpanKind::EditableText).is_none());
}

#[test]
fn structure_scanners_cover_precedence_fixture_shapes() {
    let text = "代码`10μm $x$ https://example.com`查看[价格](https://example.com/a_(b))";
    let spans = scan_structure_spans(text);
    let kinds: Vec<SpanKind> = spans.iter().map(|span| span.kind).collect();
    assert!(kinds.contains(&SpanKind::InlineCode));
    assert!(kinds.contains(&SpanKind::MarkdownLink));
    assert!(!kinds.contains(&SpanKind::LatexMath));
}

#[test]
fn structure_span_wins_when_combined_with_semantic_spans() {
    let text = "代码`10μm $x$ https://example.com`继续";
    let spans = scan_all_spans(text);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].kind, SpanKind::InlineCode);
    assert_eq!(
        &text[spans[0].start..spans[0].end],
        "`10μm $x$ https://example.com`"
    );
}

#[test]
fn url_email_scanner_merges_matches_without_changing_kinds() {
    let text = "访问HTTPS://example.com，联系 alice@example.com，另见https://example.org。";
    let spans = scan_structure_spans(text);
    let matches: Vec<(SpanKind, &str)> = spans
        .into_iter()
        .filter(|span| matches!(span.kind, SpanKind::Url | SpanKind::Email))
        .map(|span| (span.kind, &text[span.start..span.end]))
        .collect();
    assert_eq!(
        matches,
        vec![
            (SpanKind::Url, "HTTPS://example.com"),
            (SpanKind::Email, "alice@example.com"),
            (SpanKind::Url, "https://example.org")
        ]
    );
}

#[test]
fn table_separator_scanner_accepts_valid_cells_and_rejects_invalid_rows() {
    let text = "| :--- | ---: |\n| -- | --- |\n| --- | 文本 |\n| --- | --- | --- |";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::TableSeparator)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(spans, vec!["| :--- | ---: |", "| --- | --- | --- |"]);
}

#[test]
fn block_structure_scanners_cover_supported_protection_shapes() {
    let text = "---\ntitle: 10μm\n---\n<!-- 3mg/mL -->\n```text\n$x$\n```\n    Fe²⁺\n| --- | --- |\n[home]: https://example.com\n正文";
    let spans = scan_structure_spans(text);
    let kinds: Vec<SpanKind> = spans.iter().map(|span| span.kind).collect();
    for kind in [
        SpanKind::FrontMatter,
        SpanKind::HtmlComment,
        SpanKind::FencedCode,
        SpanKind::IndentedCode,
        SpanKind::TableSeparator,
        SpanKind::ReferenceDefinition,
    ] {
        assert!(kinds.contains(&kind), "missing span kind: {kind:?}");
    }
}

#[test]
fn unclosed_block_structures_do_not_consume_following_text() {
    let text = "---\ntitle: 10μm\n正文在GitHub上发布";
    let spans = scan_structure_spans(text);
    assert!(!spans.iter().any(|span| span.kind == SpanKind::FrontMatter));

    let text = "```text\n10μm\n正文在GitHub上发布";
    let spans = scan_structure_spans(text);
    assert!(!spans.iter().any(|span| span.kind == SpanKind::FencedCode));
}

/// HTML block span 必须覆盖起始行到结束行之间的全部中间行；
/// 否则块内正文会漏出 span 被当作可编辑文本格式化。
#[test]
fn html_block_span_covers_interior_lines() {
    let text = "<div class=\"notice\">\n在GitHub上发布5000元\n</DIV>\n正文在GitHub上发布";
    let spans = scan_structure_spans(text);
    let span = spans
        .iter()
        .find(|span| span.kind == SpanKind::HtmlBlock)
        .expect("html block span must be detected");
    assert_eq!(
        &text[span.start..span.end],
        "<div class=\"notice\">\n在GitHub上发布5000元\n</DIV>"
    );
}

#[test]
fn ascii_case_insensitive_search_handles_utf8_prefixes_and_boundaries() {
    assert!(contains_ascii_case_insensitive("中文</DIV>正文", "</div"));
    assert!(contains_ascii_case_insensitive(
        "prefix </sEcTiOn> suffix",
        "</section"
    ));
    assert!(!contains_ascii_case_insensitive(
        "中文<article>正文",
        "</article"
    ));
    assert!(!contains_ascii_case_insensitive("abc", ""));
}

#[test]
fn dollar_candidate_scan_handles_odd_and_even_backslash_runs() {
    let text = r"前\$a 偶数\\$x$ 后";
    let bytes = text.as_bytes();
    let first = find_next_unescaped_dollar(bytes, 0, false).expect("even dollar exists");
    assert_eq!(&text[first..first + 1], "$");
    let second =
        find_next_unescaped_dollar(bytes, first + 1, false).expect("closing dollar exists");
    assert_eq!(&text[second..second + 1], "$");
    assert!(find_next_unescaped_dollar(bytes, second + 1, false).is_none());
}

#[test]
fn single_dollar_candidate_scan_stops_at_newline() {
    let text = "前$未闭合\n后$有效$";
    let bytes = text.as_bytes();
    let start = find_next_unescaped_dollar(bytes, 0, false).expect("opening dollar exists");
    assert!(find_next_unescaped_dollar(bytes, start + 1, true).is_none());
}

#[test]
fn markdown_link_span_covers_nested_parentheses() {
    let text = "前缀[文档](https://example.com/foo_(bar_(baz)))后缀";
    let span = scan_structure_spans(text)
        .into_iter()
        .find(|span| span.kind == SpanKind::MarkdownLink)
        .expect("nested markdown link span must be detected");
    assert_eq!(
        &text[span.start..span.end],
        "[文档](https://example.com/foo_(bar_(baz)))"
    );
}

#[test]
fn latex_delimiter_scanner_merges_mixed_delimiter_passes() {
    let text = r"前\(x\)中\[y\]尾\(z\)";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::LatexMath)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(spans, vec![r"\(x\)", r"\[y\]", r"\(z\)"]);
}

#[test]
fn latex_delimiter_scanner_preserves_per_type_unclosed_behavior() {
    let text = r"前\(未闭合 \[y\] 后\(仍未闭合";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::LatexMath)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(spans, vec![r"\(", r"\[y\]"]);
}

#[test]
fn reference_link_span_preserves_label_start_for_image_like_syntax() {
    let text = "前缀![图片][logo]后缀";
    let span = scan_structure_spans(text)
        .into_iter()
        .find(|span| span.kind == SpanKind::MarkdownLink)
        .expect("reference link span must be detected");
    assert_eq!(&text[span.start..span.end], "[图片][logo]");
}

#[test]
fn inline_code_span_requires_matching_delimiter_length() {
    let text = "前缀``代码`内容``后缀";
    let span = scan_structure_spans(text)
        .into_iter()
        .find(|span| span.kind == SpanKind::InlineCode)
        .expect("inline code span must be detected");
    assert_eq!(&text[span.start..span.end], "``代码`内容``");
}

#[test]
fn unclosed_inline_code_only_protects_delimiter_run() {
    let text = "前缀```未闭合后缀";
    let span = scan_structure_spans(text)
        .into_iter()
        .find(|span| span.kind == SpanKind::InlineCode)
        .expect("unclosed delimiter span must be detected");
    assert_eq!(&text[span.start..span.end], "```");
}

#[test]
fn inline_code_scanner_preserves_multiple_and_mixed_delimiters() {
    let text = "前`一`中``二 ` 内容``后```三```再````四````尾";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::InlineCode)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(
        spans,
        vec!["`一`", "``二 ` 内容``", "```三```", "````四````"]
    );
}

#[test]
fn toml_front_matter_protects_closed_block_and_ignores_unclosed() {
    let closed = "+++\ntitle = \"在GitHub上\"\ncount = 5000\n+++\n正文在GitHub上";
    let spans: Vec<&str> = scan_structure_spans(closed)
        .into_iter()
        .filter(|span| span.kind == SpanKind::FrontMatter)
        .map(|span| &closed[span.start..span.end])
        .collect();
    assert_eq!(
        spans,
        vec!["+++\ntitle = \"在GitHub上\"\ncount = 5000\n+++"]
    );

    let unclosed = "+++\ntitle = \"在GitHub上\"\n正文在GitHub上";
    assert!(scan_structure_spans(unclosed)
        .into_iter()
        .all(|span| span.kind != SpanKind::FrontMatter));
}

#[test]
fn obsidian_wikilinks_and_embeds_handle_aliases_anchors_escapes_and_unclosed() {
    let text = "见[[目标笔记]]、[[目标#标题]]、[[目标#^block-id]]、[[目标|别名]]与![[图1.png]]；\\[[非双链]]与[[未闭合\n下一行";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::ObsidianWikilink)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(
        spans,
        vec![
            "[[目标笔记]]",
            "[[目标#标题]]",
            "[[目标#^block-id]]",
            "[[目标|别名]]",
            "![[图1.png]]",
        ]
    );
}

#[test]
fn markdown_footnotes_protect_only_markers_not_body_or_links() {
    let text = "正文引用[^1]与[^note_a-2]以及[^x](https://example.com)。\n[^1]: 这是GitHub脚注内容\n  [^note_a-2]: 缩进定义";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::MarkdownFootnote)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(spans, vec!["[^1]", "[^note_a-2]", "[^1]:", "[^note_a-2]:"]);
}

#[test]
fn markdown_callouts_protect_only_header_marker_and_fold_sign() {
    let text = "> [!NOTE]\n> [!warning]+ 自定义GitHub标题\n> > [!tip]- 折叠提示\n> [!not-a-callout](https://example.com)";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::MarkdownCallout)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(spans, vec!["[!NOTE]", "[!warning]+", "[!tip]-"]);
}

#[test]
fn typst_math_protects_block_and_display_while_excluding_currency() {
    let text = "多行：\n$\n  sum_(i=1)^n i = n(n+1)/2\n$\n单行：$ a + b = c $。\n货币：花了 $100 和 $200，或 $ 100 和 $ 200。";
    let spans: Vec<&str> = scan_structure_spans(text)
        .into_iter()
        .filter(|span| span.kind == SpanKind::TypstMath || span.kind == SpanKind::LatexMath)
        .map(|span| &text[span.start..span.end])
        .collect();
    assert_eq!(
        spans,
        vec!["$\n  sum_(i=1)^n i = n(n+1)/2\n$", "$ a + b = c $",]
    );
}
