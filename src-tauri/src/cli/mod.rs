//! 非交互命令行模式：stdin / 剪贴板 / 单文件 / 多文件与目录批处理 → 引擎 → stdout / 文件 / `--in-place` / `--check` / `--diff` / `--stats`，
//! 以及只读查询模式（`--list-rules` / `--list-presets`）。
//!
//! 与 TUI 共享同一套 `RuleSelection` 构建逻辑（见 `super::settings`），
//! 优先级链：
//! - 规则集：`--rules` > `--preset` > `--config` / 共享 `rules.yaml` > 默认规则，再叠加 `--disable` / `--enable`；
//! - 自定义替换：`--preset` > `--config` / 共享 `rules.yaml` > 空列表；
//! - 简繁转换：`--conversion` > `--preset` > `--config` / 共享 `rules.yaml` > `none`。
//!
//! 仅使用标准库解析参数，不引入 clap。

mod args;
mod clipboard_cmd;
mod filter;
mod io_batch;
mod list;
mod report;
mod request;

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read, Write};

use crate::engine::{render_unified_diff, DiffSkipReason, FormatOptions, FormatRequest, RuleMeta};
use crate::shared_config as settings;

pub use args::{parse, usage, usage_cli, Cli, ListFormat, RulesMode};
pub use report::StatsFormat;

/// 成功（`--check` 模式下表示全部输入无需改动）。
pub const EXIT_OK: i32 = 0;
/// `--check` 模式下检测到至少一个输入需要排版。
pub const EXIT_CHECK_FAILED: i32 = 1;
/// 参数错误、互斥冲突、配置/IO/编码失败、安全策略拒绝或引擎错误。
pub const EXIT_ERROR: i32 = 2;

/// 收集 enable/disable 中不存在的规则 key，供调用方向 stderr 警告。
pub fn unknown_filter_keys(cli: &Cli, rules: &[RuleMeta]) -> Vec<String> {
    let mut unknown = Vec::new();
    for key in cli.enable.iter().chain(cli.disable.iter()) {
        if !rules.iter().any(|rule| &rule.key == key) && !unknown.contains(key) {
            unknown.push(key.clone());
        }
    }
    unknown
}

/// 构建本次运行使用的 `RuleSelection`。
///
/// 基础集优先级：显式 `--rules` > `--preset` > 共享/显式配置规则选择 > 默认规则；
/// 然后依序应用 `--disable` 与 `--enable`，最终归一化为规范形式。
pub fn build_selection(
    cli: &Cli,
    rules: &[RuleMeta],
    shared: Option<crate::engine::RuleSelection>,
    preset_selection: Option<crate::engine::RuleSelection>,
) -> crate::engine::RuleSelection {
    let mut keys: BTreeSet<String> = match cli.rules_mode {
        Some(RulesMode::All) => rules.iter().map(|rule| rule.key.clone()).collect(),
        Some(RulesMode::Defaults) => rules
            .iter()
            .filter(|rule| rule.default)
            .map(|rule| rule.key.clone())
            .collect(),
        Some(RulesMode::None) => BTreeSet::new(),
        None => preset_selection
            .map(|selection| settings::expand_selection(&selection, rules))
            .or_else(|| shared.map(|selection| settings::expand_selection(&selection, rules)))
            .unwrap_or_else(|| {
                rules
                    .iter()
                    .filter(|rule| rule.default)
                    .map(|rule| rule.key.clone())
                    .collect()
            }),
    };
    for key in &cli.disable {
        keys.remove(key);
    }
    for key in &cli.enable {
        keys.insert(key.clone());
    }
    settings::canonical_selection(&keys, rules)
}

/// 执行非交互流程，返回进程退出码（0=成功/无改动，1=--check 发现改动，2=错误）。
pub fn run_non_interactive(cli: &Cli) -> i32 {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    match run_with_writers(cli, &mut stdout, &mut stderr) {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(stderr, "文案净排：{message}");
            EXIT_ERROR
        }
    }
}

fn write_body_to_stdout(output: &str, stdout: &mut dyn Write) -> Result<(), String> {
    stdout
        .write_all(output.as_bytes())
        .and_then(|()| {
            if output.ends_with('\n') {
                Ok(())
            } else {
                writeln!(stdout)
            }
        })
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("写入标准输出失败：{error}"))
}

pub(super) fn emit_unified_diff(
    label: &str,
    original: &str,
    formatted: &str,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<(), String> {
    let old_header = format!("a/{label}");
    let new_header = format!("b/{label}");
    match render_unified_diff(original, formatted, &old_header, &new_header) {
        Ok(diff) if diff.is_empty() => Ok(()),
        Ok(diff) => stdout
            .write_all(diff.as_bytes())
            .and_then(|()| stdout.flush())
            .map_err(|error| format!("写入差异输出失败：{error}")),
        Err(DiffSkipReason::TooLarge) => {
            let _ = writeln!(
                stderr,
                "提示：{label} 文本超过差异计算上限（{} 字符），已跳过 unified diff 渲染。",
                crate::engine::MAX_DIFF_CODE_POINTS
            );
            Ok(())
        }
        Err(DiffSkipReason::Timeout) => {
            let _ = writeln!(
                stderr,
                "提示：{label} 差异计算超时，已跳过 unified diff 渲染。"
            );
            Ok(())
        }
    }
}

pub(super) fn emit_reports(
    cli: &Cli,
    reports: Vec<report::FileReport>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<i32, String> {
    let summary = report::aggregate_stats(reports);

    if cli.check {
        report::write_check_summary(&summary, stderr)
            .map_err(|error| format!("写入校验摘要失败：{error}"))?;
    }

    if let Some(format) = cli.stats {
        let has_body_stdout =
            !cli.clipboard && !cli.check && !cli.diff && !cli.in_place && cli.output.is_none();
        let stats_to_stdout = !has_body_stdout && !cli.diff;
        let sink: &mut dyn Write = if stats_to_stdout { stdout } else { stderr };
        match format {
            StatsFormat::Text => report::write_stats_text(&summary, sink),
            StatsFormat::Json => report::write_stats_json(&summary, sink),
        }
        .map_err(|error| format!("写入统计输出失败：{error}"))?;
    }

    if cli.check && summary.files_changed > 0 {
        Ok(EXIT_CHECK_FAILED)
    } else {
        Ok(EXIT_OK)
    }
}

fn run_with_writers(
    cli: &Cli,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<i32, String> {
    cli.validate()?;

    // 0) 只读查询模式（--list-rules / --list-presets）
    if let Some(format) = cli.list_rules {
        list::run_list_rules(format, stdout)?;
        return Ok(EXIT_OK);
    }
    if let Some(format) = cli.list_presets {
        list::run_list_presets(cli, format, stdout)?;
        return Ok(EXIT_OK);
    }

    let request_config = request::resolve_request_config(cli, stderr)?;

    // 1) 剪贴板模式（--clipboard）
    if cli.clipboard {
        return clipboard_cmd::run_clipboard(cli, &request_config, stdout, stderr);
    }

    let opts = FormatOptions {
        include_diff: false,
    };

    // 2) stdin 或无输入仅指定 --output（兼容原有行为）
    if cli.stdin || cli.inputs.is_empty() {
        let original = if cli.stdin {
            let mut buffer = String::new();
            io::stdin()
                .read_to_string(&mut buffer)
                .map_err(|error| format!("读取标准输入失败：{error}"))?;
            buffer
        } else {
            String::new()
        };

        let request = FormatRequest {
            text: original.clone(),
            selection: request_config.selection.clone(),
            replacements: request_config.replacements.clone(),
            conversion: request_config.conversion,
        };
        let outcome = crate::engine::format_text_detailed(&request, &opts)?;

        if cli.diff {
            emit_unified_diff("<stdin>", &original, &outcome.text, stdout, stderr)?;
        } else if let Some(path) = &cli.output {
            fs::write(path, outcome.text.as_bytes())
                .map_err(|error| format!("写入输出文件 {} 失败：{error}", path.display()))?;
        } else if !cli.check {
            write_body_to_stdout(&outcome.text, stdout)?;
        }

        let report_item =
            report::FileReport::from_outcome("<stdin>".to_string(), &original, &outcome);
        return emit_reports(cli, vec![report_item], stdout, stderr);
    }

    // 3) 文件 / 目录批处理
    let dir_filter = filter::DirFilter::new(&cli.includes, &cli.excludes, cli.no_ignore)?;
    let targets = io_batch::collect_targets(
        &cli.inputs,
        &cli.extensions,
        &dir_filter,
        cli.in_place,
        stderr,
    )?;

    if cli.output.is_some() {
        if targets.len() != 1 || targets[0].from_dir {
            return Err(
                "--output 仅支持单个普通文件或 --stdin，不支持目录或多文件输入".to_string(),
            );
        }
    } else if !cli.check
        && !cli.diff
        && !cli.in_place
        && (targets.len() > 1 || targets.iter().any(|t| t.from_dir))
    {
        return Err("多文件或目录批处理请配合 --in-place、--check 或 --diff 使用".to_string());
    }

    let mut reports = Vec::with_capacity(targets.len());
    for target in &targets {
        let Some(original) = io_batch::read_target_text(target, stderr)? else {
            continue;
        };

        let request = FormatRequest {
            text: original.clone(),
            selection: request_config.selection.clone(),
            replacements: request_config.replacements.clone(),
            conversion: request_config.conversion,
        };
        let outcome = crate::engine::format_text_detailed(&request, &opts)?;
        let changed = outcome.text != original;
        let diff_label = report::display_path_for_diff(&target.path);

        if cli.in_place && changed {
            io_batch::write_file_atomic(&target.path, &outcome.text)?;
        }

        if cli.diff {
            emit_unified_diff(&diff_label, &original, &outcome.text, stdout, stderr)?;
        } else if let Some(out_path) = &cli.output {
            fs::write(out_path, outcome.text.as_bytes())
                .map_err(|error| format!("写入输出文件 {} 失败：{error}", out_path.display()))?;
        } else if !cli.check && !cli.in_place {
            write_body_to_stdout(&outcome.text, stdout)?;
        }

        reports.push(report::FileReport::from_outcome(
            target.path.display().to_string(),
            &original,
            &outcome,
        ));
    }

    emit_reports(cli, reports, stdout, stderr)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::engine::RuleSelection;

    fn flags(args: &[&str]) -> Cli {
        let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        parse(&owned).expect("args should parse")
    }

    #[test]
    fn rules_mode_overrides_shared_selection() {
        let rules = crate::engine::default_rules();
        let shared = RuleSelection::None;
        match build_selection(&flags(&["--rules", "all"]), &rules, Some(shared), None) {
            RuleSelection::All => {}
            other => panic!("expected All, got {other:?}"),
        }
    }

    #[test]
    fn no_mode_no_shared_falls_back_to_defaults() {
        let rules = crate::engine::default_rules();
        match build_selection(&flags(&[]), &rules, None, None) {
            RuleSelection::Defaults => {}
            other => panic!("expected Defaults, got {other:?}"),
        }
    }

    #[test]
    fn shared_selection_is_used_without_explicit_mode() {
        let rules = crate::engine::default_rules();
        match build_selection(&flags(&[]), &rules, Some(RuleSelection::None), None) {
            RuleSelection::None => {}
            other => panic!("expected None, got {other:?}"),
        }
    }

    #[test]
    fn enable_disable_adjust_base_set() {
        let rules = crate::engine::default_rules();
        let disabled: Vec<String> = rules.iter().map(|r| r.key.clone()).collect();
        let mut args = vec!["--rules".to_string(), "defaults".to_string()];
        for key in &disabled {
            args.push("--disable".to_string());
            args.push(key.clone());
        }
        match build_selection(&parse(&args).unwrap(), &rules, None, None) {
            RuleSelection::None => {}
            other => panic!("expected None, got {other:?}"),
        }
    }

    #[test]
    fn preset_provides_base_selection_when_no_explicit_rules_mode() {
        let rules = crate::engine::default_rules();
        let preset_selection = crate::engine::presets()
            .into_iter()
            .find(|preset| preset.key == "pdf-cleaning")
            .map(|preset| preset.selection);
        match build_selection(
            &flags(&["--preset", "pdf-cleaning"]),
            &rules,
            None,
            preset_selection,
        ) {
            RuleSelection::Only { keys } => {
                assert!(!keys.is_empty(), "pdf-cleaning preset should enable rules");
            }
            other => panic!("expected Only, got {other:?}"),
        }
    }

    #[test]
    fn unknown_filter_keys_are_reported_once() {
        let rules = crate::engine::default_rules();
        let cli = flags(&[
            "--enable",
            "ghost-a",
            "--enable",
            "ghost-a",
            "--disable",
            "ghost-b",
        ]);
        assert_eq!(
            unknown_filter_keys(&cli, &rules),
            vec!["ghost-a".to_string(), "ghost-b".to_string()]
        );
    }

    fn temp_cli_file(tag: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "copypolish-cli-{}-{tag}-{n}.txt",
            std::process::id()
        ))
    }

    #[test]
    fn run_formats_file_to_file_and_leaves_config_untouched() {
        let input_path = temp_cli_file("input");
        let output_path = temp_cli_file("output");
        fs::write(&input_path, "在LeanCloud上，花了5000元").expect("write input fixture");

        let cli = flags(&[
            "--input",
            &*input_path.to_string_lossy(),
            "--output",
            &*output_path.to_string_lossy(),
            "--no-config",
        ]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        assert_eq!(
            run_with_writers(&cli, &mut stdout, &mut stderr),
            Ok(EXIT_OK)
        );

        let formatted = fs::read_to_string(&output_path).expect("output file exists");
        assert_eq!(formatted.trim(), "在 LeanCloud 上，花了 5000 元");

        let _ = fs::remove_file(&input_path);
        let _ = fs::remove_file(&output_path);
    }

    #[test]
    fn missing_input_file_and_unknown_preset_return_exit_code_2() {
        let missing = temp_cli_file("missing");
        let cli = flags(&[
            "--input",
            &*missing.to_string_lossy(),
            "--no-config",
            "--output",
            &*temp_cli_file("never").to_string_lossy(),
        ]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let error =
            run_with_writers(&cli, &mut stdout, &mut stderr).expect_err("missing file must fail");
        assert!(error.contains("读取输入文件"), "got: {error}");
        assert_eq!(run_non_interactive(&cli), EXIT_ERROR);

        let bad_preset = flags(&["--stdin", "--preset", "nonexistent", "--no-config"]);
        let err = run_with_writers(&bad_preset, &mut stdout, &mut stderr)
            .expect_err("unknown preset must fail");
        assert!(err.contains("未知预设"), "got: {err}");
        assert_eq!(run_non_interactive(&bad_preset), EXIT_ERROR);
    }

    #[test]
    fn check_stats_json_routes_to_stdout_and_diff_routes_stats_to_stderr() {
        let input_path = temp_cli_file("stats-routing");
        fs::write(&input_path, "在LeanCloud上，花了5000元\n").unwrap();

        let cli_check_json = flags(&[
            "--check",
            "--stats=json",
            "--no-config",
            &*input_path.to_string_lossy(),
        ]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        assert_eq!(
            run_with_writers(&cli_check_json, &mut stdout, &mut stderr),
            Ok(EXIT_CHECK_FAILED)
        );
        let parsed: serde_json::Value =
            serde_json::from_slice(&stdout).expect("stdout should be valid JSON");
        assert_eq!(parsed["filesChanged"], 1);
        assert!(String::from_utf8_lossy(&stderr).contains("需要排版"));

        let cli_diff_json = flags(&[
            "--check",
            "--diff",
            "--stats=json",
            "--no-config",
            &*input_path.to_string_lossy(),
        ]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        assert_eq!(
            run_with_writers(&cli_diff_json, &mut stdout, &mut stderr),
            Ok(EXIT_CHECK_FAILED)
        );
        let stdout_str = String::from_utf8_lossy(&stdout);
        assert!(stdout_str.contains("--- a/"));
        assert!(stdout_str.contains("+在 LeanCloud 上，花了 5000 元"));
        let stderr_str = String::from_utf8_lossy(&stderr);
        assert!(stderr_str.contains("\"filesChanged\": 1"));

        let _ = fs::remove_file(&input_path);
    }
}
