// 集成测试：cleanup.invisible-chars 与 cleanup.nbsp-to-space 的结构保护、组合、幂等与反例验证。

use chinese_copywriting_formatter_lib::engine::{
    self, format_text, presets, registry::keys, CharacterConversion, FormatRequest, RuleSelection,
};

fn format_with_keys(text: &str, selected: &[&str]) -> String {
    let req = FormatRequest {
        text: text.to_string(),
        selection: RuleSelection::Only {
            keys: selected.iter().map(|k| (*k).to_string()).collect(),
        },
        replacements: Vec::new(),
        conversion: CharacterConversion::None,
    };
    format_text(&req).expect("format should succeed")
}

#[test]
fn invisible_chars_protects_code_url_math_and_front_matter_bom() {
    let keys = &[keys::CLEANUP_INVISIBLE_CHARS];

    // 行内代码与 fenced code block 内的不可见字符必须保留。
    let inline_code = "正文\u{200B}与 `a\u{200B}b` 混合";
    assert_eq!(
        format_with_keys(inline_code, keys),
        "正文与 `a\u{200B}b` 混合"
    );

    let fenced = "前\u{200B}文\n```\ncode\u{200B}line\n```\n后\u{FEFF}文";
    assert_eq!(
        format_with_keys(fenced, keys),
        "前文\n```\ncode\u{200B}line\n```\n后文"
    );

    // LaTeX 公式内保持不变。
    let math = "公式\u{200B} $x\u{200B}y$ 结束";
    assert_eq!(format_with_keys(math, keys), "公式 $x\u{200B}y$ 结束");

    // URL 内保持不变。
    let url = "访问\u{200B} https://a.com/\u{200B}?x 结束";
    assert_eq!(
        format_with_keys(url, keys),
        "访问 https://a.com/\u{200B}?x 结束"
    );

    // 文件首 BOM + YAML Front Matter 保持不变。
    let fm = "\u{FEFF}---\ntitle: demo\n---\n正\u{FEFF}文";
    assert_eq!(
        format_with_keys(fm, keys),
        "\u{FEFF}---\ntitle: demo\n---\n正文"
    );
}

#[test]
fn invisible_chars_preserves_emoji_zwj_and_script_joiners_through_pipeline() {
    let keys = &[keys::CLEANUP_INVISIBLE_CHARS, keys::SPACING_CJK_LATIN];
    let text = "家庭👨‍👩‍👧彩虹🏳️‍🌈开发👩🏽‍💻火焰❤️‍🔥波斯语می\u{200C}خواهم天城文क्\u{200D}ष";
    assert_eq!(format_with_keys(text, keys), text);
}

#[test]
fn invisible_chars_preserves_nbsp_fullwidth_space_and_bidi_controls() {
    let keys = &[keys::CLEANUP_INVISIBLE_CHARS];
    let text = "10\u{00A0}km 全角\u{3000}空格 方向\u{200E}\u{200F}\u{202A}\u{2066}保留";
    assert_eq!(format_with_keys(text, keys), text);
}

#[test]
fn invisible_chars_url_adjacent_cjk_does_not_absorb_cjk_into_url() {
    let keys = &[keys::CLEANUP_INVISIBLE_CHARS, keys::SPACING_CJK_LATIN];
    // URL 扫描器将紧贴 URL 末尾的 U+200B 视为 URL span 的一部分加以保护，
    // 不会将后续中文吸入 URL，且输出保持幂等。
    let text = "查看https://a.com\u{200B}中文";
    let once = format_with_keys(text, keys);
    assert_eq!(once, "查看 https://a.com\u{200B}中文");
    assert_eq!(format_with_keys(&once, keys), once);
}

#[test]
fn invisible_chars_composes_with_spacing_and_cleanup_rules() {
    // 隐藏字符阻断中英文插空的典型场景。
    assert_eq!(
        format_with_keys(
            "在\u{200B}GitHub上",
            &[keys::CLEANUP_INVISIBLE_CHARS, keys::SPACING_CJK_LATIN]
        ),
        "在 GitHub 上"
    );

    // 不可见字符 + NBSP + 连续空格折叠 + 中文内部空格。
    assert_eq!(
        format_with_keys(
            "复\u{200B}\u{00A0} \u{00A0}制的\u{200D}中\u{00A0}文",
            &[
                keys::CLEANUP_INVISIBLE_CHARS,
                keys::CLEANUP_NBSP_TO_SPACE,
                keys::CLEANUP_COLLAPSE_HORIZONTAL_SPACES,
                keys::CLEANUP_CJK_INTERNAL_SPACE,
            ]
        ),
        "复制的中文"
    );
}

#[test]
fn nbsp_to_space_protects_code_and_math_and_preserves_fullwidth_space() {
    let keys = &[keys::CLEANUP_NBSP_TO_SPACE];
    let text =
        "正\u{00A0}文 `a\u{00A0}b` $x\u{00A0}y$ 全角\u{3000}空格 窄\u{202F}空格 数\u{2007}字";
    assert_eq!(
        format_with_keys(text, keys),
        "正 文 `a\u{00A0}b` $x\u{00A0}y$ 全角\u{3000}空格 窄 空格 数 字"
    );
}

#[test]
fn pdf_cleaning_preset_cleans_invisible_chars_and_nbsp() {
    let pdf = presets()
        .into_iter()
        .find(|p| p.key == "pdf-cleaning")
        .expect("pdf-cleaning preset exists");
    let req = pdf.to_request("在\u{200B}GitHub\u{00A0}\u{00A0}上[1]".to_string());
    let out = format_text(&req).expect("pdf preset format succeeds");
    assert_eq!(out, "在 GitHub 上");
}

#[test]
fn new_rules_are_default_off_and_idempotent() {
    let defaults = engine::enabled_defaults();
    assert!(!defaults.iter().any(|k| k == keys::CLEANUP_INVISIBLE_CHARS));
    assert!(!defaults.iter().any(|k| k == keys::CLEANUP_NBSP_TO_SPACE));

    let sample = "在\u{200B}GitHub\u{00A0}上👨‍👩‍👧 `a\u{200B}b` می\u{200C}خواهم\r\n第二\u{00AD}行";
    let all_keys: Vec<String> = engine::rules().iter().map(|r| r.meta.key.clone()).collect();
    let req1 = FormatRequest {
        text: sample.to_string(),
        selection: RuleSelection::Only {
            keys: all_keys.clone(),
        },
        replacements: Vec::new(),
        conversion: CharacterConversion::None,
    };
    let out1 = format_text(&req1).unwrap();
    let req2 = FormatRequest {
        text: out1.clone(),
        selection: RuleSelection::Only { keys: all_keys },
        replacements: Vec::new(),
        conversion: CharacterConversion::None,
    };
    let out2 = format_text(&req2).unwrap();
    assert_eq!(out1, out2);
}
