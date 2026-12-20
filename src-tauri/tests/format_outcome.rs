// 集成测试：format_text_detailed 命中统计、结构化 diff 不变式与资源上限保护。

use chinese_copywriting_formatter_lib::engine::{
    self, format_text, format_text_detailed, registry::keys, CharacterConversion, DiffOp,
    DiffSkipReason, FormatOptions, FormatRequest, ReplacementPair, RuleSelection,
    MAX_DIFF_CODE_POINTS,
};

fn req(text: &str, selection: RuleSelection) -> FormatRequest {
    FormatRequest {
        text: text.to_string(),
        selection,
        replacements: Vec::new(),
        conversion: CharacterConversion::None,
    }
}

#[test]
fn detailed_text_matches_format_text_and_counts_rule_hits() {
    let input = "在\u{200B}GitHub上，花了5000元！！";
    let request = req(
        input,
        RuleSelection::Only {
            keys: vec![
                keys::CLEANUP_INVISIBLE_CHARS.to_string(),
                keys::PUNCT_NO_REPETITION.to_string(),
                keys::SPACING_CJK_LATIN.to_string(),
                keys::SPACING_CJK_NUMBER.to_string(),
            ],
        },
    );

    let plain = format_text(&request).unwrap();
    let outcome = format_text_detailed(&request, &FormatOptions { include_diff: true }).unwrap();
    assert_eq!(outcome.text, plain);
    assert_eq!(outcome.text, "在 GitHub 上，花了 5000 元！");
    assert_eq!(outcome.diff_skipped, None);
    assert!(outcome.total_changes > 0);

    let hit_map: std::collections::HashMap<&str, u32> = outcome
        .rule_hits
        .iter()
        .map(|h| (h.key.as_str(), h.count))
        .collect();
    assert_eq!(hit_map.get(keys::CLEANUP_INVISIBLE_CHARS), Some(&1));
    assert_eq!(hit_map.get(keys::PUNCT_NO_REPETITION), Some(&1));
    assert_eq!(hit_map.get(keys::SPACING_CJK_LATIN), Some(&2));
    assert_eq!(hit_map.get(keys::SPACING_CJK_NUMBER), Some(&2));
}

#[test]
fn detailed_counts_blank_line_cleanup_and_custom_replacements() {
    let request = FormatRequest {
        text: "第一段 foo。\n\n\n\n第二段 foo。".to_string(),
        selection: RuleSelection::Only {
            keys: vec![keys::CLEANUP_LIMIT_BLANK_LINES.to_string()],
        },
        replacements: vec![ReplacementPair {
            from: "foo".to_string(),
            to: "bar".to_string(),
            active: true,
            is_regex: false,
        }],
        conversion: CharacterConversion::None,
    };

    let outcome = format_text_detailed(&request, &FormatOptions { include_diff: true }).unwrap();
    assert_eq!(outcome.text, "第一段 bar。\n\n第二段 bar。");
    assert_eq!(outcome.request_hits.replacements, 2);
    assert_eq!(outcome.rule_hits.len(), 1);
    assert_eq!(outcome.rule_hits[0].key, keys::CLEANUP_LIMIT_BLANK_LINES);
    assert_eq!(outcome.rule_hits[0].count, 1);
}

#[test]
fn include_diff_false_omits_diff_but_preserves_counts() {
    let request = req("在GitHub上", RuleSelection::Defaults);
    let outcome = format_text_detailed(
        &request,
        &FormatOptions {
            include_diff: false,
        },
    )
    .unwrap();
    assert_eq!(outcome.text, "在 GitHub 上");
    assert_eq!(outcome.diff, None);
    assert_eq!(outcome.diff_skipped, None);
    assert_eq!(outcome.total_changes, 2);
    assert_eq!(outcome.rule_hits.len(), 1);
}

#[test]
fn diff_invariants_hold_on_crlf_and_emoji_inputs() {
    let input = "第一行👨‍👩‍👧在GitHub上\r\n第二行，花了5000元\r\n";
    let request = req(input, RuleSelection::Defaults);
    let outcome = format_text_detailed(&request, &FormatOptions { include_diff: true }).unwrap();
    let segments = outcome.diff.expect("diff should be present");

    let rebuilt_old: String = segments
        .iter()
        .filter(|s| s.op != DiffOp::Insert)
        .map(|s| s.text.as_str())
        .collect();
    let rebuilt_new: String = segments
        .iter()
        .filter(|s| s.op != DiffOp::Delete)
        .map(|s| s.text.as_str())
        .collect();
    assert_eq!(rebuilt_old, input);
    assert_eq!(rebuilt_new, outcome.text);
    assert!(outcome.text.contains("\r\n"));
    assert!(segments.iter().any(|s| s.text.contains("👨‍👩‍👧")));
}

#[test]
fn diff_is_skipped_when_input_exceeds_code_point_limit() {
    let large = format!("在GitHub上{}", "a".repeat(MAX_DIFF_CODE_POINTS + 1));
    let request = req(&large, RuleSelection::Defaults);
    let outcome = format_text_detailed(&request, &FormatOptions { include_diff: true }).unwrap();
    assert_eq!(outcome.diff, None);
    assert_eq!(outcome.diff_skipped, Some(DiffSkipReason::TooLarge));
    assert!(outcome.total_changes >= 1);
    assert!(!outcome.rule_hits.is_empty());
}

#[test]
fn unchanged_input_reports_zero_changes_and_empty_hits() {
    let request = req("已经是规范的中文排版。", RuleSelection::Defaults);
    let outcome = format_text_detailed(&request, &FormatOptions { include_diff: true }).unwrap();
    assert_eq!(outcome.total_changes, 0);
    assert!(outcome.rule_hits.is_empty());
    assert_eq!(outcome.request_hits.replacements, 0);
    assert_eq!(outcome.request_hits.conversion, 0);
    assert_eq!(outcome.diff_skipped, None);
    assert_eq!(
        outcome.diff.unwrap(),
        vec![engine::DiffSegment {
            op: DiffOp::Equal,
            text: "已经是规范的中文排版。".to_string(),
        }]
    );
}
