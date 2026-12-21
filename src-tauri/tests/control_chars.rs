use chinese_copywriting_formatter_lib::engine::{
    format_text, format_text_detailed, registry::keys, FormatOptions, FormatRequest, RuleSelection,
};

fn format_with_keys(text: &str, rule_keys: &[&str]) -> String {
    let req = FormatRequest {
        text: text.to_string(),
        selection: RuleSelection::Only {
            keys: rule_keys.iter().map(|k| k.to_string()).collect(),
        },
        replacements: Vec::new(),
        conversion: Default::default(),
    };
    format_text(&req).expect("format_text should succeed")
}

#[test]
fn protects_code_blocks_inline_code_urls_emails_math_and_front_matter() {
    let input = concat!(
        "---\n",
        "title: \"a\u{0007}b\u{202E}c\"\n",
        "---\n\n",
        "正文\u{0007}与\u{202E}方向\u{202C}和\u{000C}换行。\n\n",
        "行内 `code\u{0007}\u{202E}x` 链接 https://example.com/a\u{0007}b 邮箱 a@b.com。\n\n",
        "公式 $a\u{0007}+b\u{202E}$。\n\n",
        "```rust\n",
        "let s = \"x\u{0007}\u{202E}y\";\n",
        "```\n"
    );
    let out = format_with_keys(
        input,
        &[keys::CLEANUP_BIDI_CONTROLS, keys::CLEANUP_CONTROL_CHARS],
    );
    assert!(out.contains("title: \"a\u{0007}b\u{202E}c\""));
    assert!(out.contains("正文与方向和 换行。"));
    assert!(out.contains("`code\u{0007}\u{202E}x`"));
    assert!(out.contains("https://example.com/a\u{0007}b"));
    assert!(out.contains("$a\u{0007}+b\u{202E}$"));
    assert!(out.contains("let s = \"x\u{0007}\u{202E}y\";"));
    // 幂等性
    let second = format_with_keys(
        &out,
        &[keys::CLEANUP_BIDI_CONTROLS, keys::CLEANUP_CONTROL_CHARS],
    );
    assert_eq!(second, out);
}

#[test]
fn url_adjacent_bidi_does_not_absorb_cjk_and_is_idempotent() {
    let input = "访问 https://a.com\u{202E}中文 结束";
    let once = format_with_keys(input, &[keys::CLEANUP_BIDI_CONTROLS]);
    let twice = format_with_keys(&once, &[keys::CLEANUP_BIDI_CONTROLS]);
    assert!(once.contains("中文"));
    assert_eq!(once, twice);
}

#[test]
fn composes_with_invisible_collapse_and_cjk_internal_space_and_preserves_crlf() {
    let input = "中\u{200D}\u{0007}文\u{000C}\u{000B}测试\r\n第二行\u{202E}12\u{202C}元";
    let out = format_with_keys(
        input,
        &[
            keys::CLEANUP_BIDI_CONTROLS,
            keys::CLEANUP_CONTROL_CHARS,
            keys::CLEANUP_INVISIBLE_CHARS,
            keys::CLEANUP_COLLAPSE_HORIZONTAL_SPACES,
            keys::CLEANUP_CJK_INTERNAL_SPACE,
        ],
    );
    assert_eq!(out, "中文测试\r\n第二行12元");
}

#[test]
fn records_rule_hits_for_both_control_rules() {
    let req = FormatRequest {
        text: "价格\u{202E}12\u{202C}元\u{0007}结束".to_string(),
        selection: RuleSelection::Only {
            keys: vec![
                keys::CLEANUP_BIDI_CONTROLS.to_string(),
                keys::CLEANUP_CONTROL_CHARS.to_string(),
            ],
        },
        replacements: Vec::new(),
        conversion: Default::default(),
    };
    let outcome = format_text_detailed(&req, &FormatOptions::default()).unwrap();
    assert_eq!(outcome.text, "价格12元结束");
    assert!(outcome
        .rule_hits
        .iter()
        .any(|hit| hit.key == keys::CLEANUP_BIDI_CONTROLS && hit.count > 0));
    assert!(outcome
        .rule_hits
        .iter()
        .any(|hit| hit.key == keys::CLEANUP_CONTROL_CHARS && hit.count > 0));
}

#[test]
fn bidi_guard_keeps_rtl_line_while_cleaning_cjk_line() {
    let input = "שלום \u{200E}123\u{200F}\n价格\u{202E}12\u{202C}元";
    let out = format_with_keys(input, &[keys::CLEANUP_BIDI_CONTROLS]);
    assert_eq!(out, "שלום \u{200E}123\u{200F}\n价格12元");
}
