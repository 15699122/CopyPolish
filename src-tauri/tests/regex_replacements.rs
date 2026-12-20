use chinese_copywriting_formatter_lib::engine::{
    format_text, format_text_detailed, validate_replacements, FormatOptions, FormatRequest,
    ReplacementPair, RuleSelection, MAX_REGEX_PATTERN_BYTES, MAX_REGEX_REPLACEMENTS,
};

fn format_with_replacements(
    text: &str,
    replacements: Vec<ReplacementPair>,
) -> Result<String, String> {
    format_text(&FormatRequest {
        text: text.to_string(),
        selection: RuleSelection::None,
        replacements,
        conversion: Default::default(),
    })
}

fn re(from: &str, to: &str) -> ReplacementPair {
    ReplacementPair {
        from: from.to_string(),
        to: to.to_string(),
        active: true,
        is_regex: true,
    }
}

#[test]
fn literal_replacement_stays_exact_with_dollar_signs() {
    let out = format_with_replacements(
        "价格 $1 保留",
        vec![ReplacementPair {
            from: "$1".to_string(),
            to: "$$100".to_string(),
            active: true,
            is_regex: false,
        }],
    )
    .unwrap();
    assert_eq!(out, "价格 $$100 保留");
}

#[test]
fn regex_supports_numbered_named_and_escaped_dollar_captures() {
    let out = format_with_replacements(
        "v1.2 和 v3.4",
        vec![re(r"v(?P<maj>\d+)\.(\d+)", "版本 ${maj}.$2 ($$)")],
    )
    .unwrap();
    assert_eq!(out, "版本 1.2 ($) 和 版本 3.4 ($)");
}

#[test]
fn missing_capture_group_returns_error() {
    let err = format_with_replacements("v1", vec![re(r"v(\d+)", "$2")]).unwrap_err();
    assert!(err.contains("missing capture group"), "err={err}");

    let err = format_with_replacements("v1", vec![re(r"v(?P<maj>\d+)", "${minor}")]).unwrap_err();
    assert!(err.contains("missing capture group"), "err={err}");

    let issues = validate_replacements(&[re(r"v(\d+)", "$2")]);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].index, 0);
}

#[test]
fn zero_length_match_does_not_replace() {
    assert_eq!(
        format_with_replacements("abc", vec![re(r"^", "前缀")]).unwrap(),
        "abc"
    );
    assert_eq!(
        format_with_replacements("abc", vec![re(r"a*", "X")]).unwrap(),
        "Xbc"
    );
}

#[test]
fn multiline_anchors_and_crlf_roundtrip() {
    let out = format_with_replacements("foo\r\nbar", vec![re(r"^([a-z]+)$", "[$1]")]).unwrap();
    assert_eq!(out, "[foo]\r\n[bar]");
}

#[test]
fn skips_protected_ranges_and_inactive_invalid_regex() {
    let input = "正文 v1.2 `code v1.2` https://example.com/v1.2 $v1.2$";
    let out = format_with_replacements(
        input,
        vec![
            ReplacementPair {
                from: "(unclosed".to_string(),
                to: "bad".to_string(),
                active: false,
                is_regex: true,
            },
            re(r"v(\d+)\.(\d+)", "版本 $1.$2"),
        ],
    )
    .unwrap();
    assert_eq!(
        out,
        "正文 版本 1.2 `code v1.2` https://example.com/v1.2 $v1.2$"
    );
}

#[test]
fn invalid_regex_and_limits_fail_without_panic() {
    let err = format_with_replacements("abc", vec![re("(", "x")]).unwrap_err();
    assert!(err.contains("invalid regex replacement #1: syntax"));

    let too_many = vec![re("a", "b"); MAX_REGEX_REPLACEMENTS + 1];
    let err = format_with_replacements("a", too_many).unwrap_err();
    assert!(err.contains("regex replacements exceed the 32 item limit"));

    let too_long = vec![re(&"a".repeat(MAX_REGEX_PATTERN_BYTES + 1), "b")];
    let err = format_with_replacements("a", too_long).unwrap_err();
    assert!(err.contains("regex replacement pattern exceeds the 1 KiB limit"));

    let too_big = vec![re("([a-z]{100}){100}", "b")];
    let err = format_with_replacements("a", too_big).unwrap_err();
    assert!(err.contains("exceeds the compiled size limit"), "err={err}");
}

#[test]
fn detailed_outcome_matches_format_text_and_counts_regex_hits() {
    let req = FormatRequest {
        text: "v1.2 v3.4".to_string(),
        selection: RuleSelection::None,
        replacements: vec![re(r"v(\d+)\.(\d+)", "V$1.$2")],
        conversion: Default::default(),
    };
    let text = format_text(&req).unwrap();
    let outcome = format_text_detailed(&req, &FormatOptions::default()).unwrap();
    assert_eq!(outcome.text, text);
    assert_eq!(outcome.request_hits.replacements, 2);
}
