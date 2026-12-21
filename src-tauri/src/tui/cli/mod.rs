//! 非交互命令行模式：stdin / 单文件 / 多文件与目录批处理 → 引擎 → stdout / 文件 / `--in-place` / `--check` / `--diff` / `--stats`。
//!
//! 与 TUI 共享同一套 `RuleSelection` 构建逻辑（见 `super::settings`），
//! 优先级为：显式 `--rules` > `--preset` > 共享 `rules.yaml` > 默认规则。
//! 仅使用标准库解析参数，不引入 clap。

mod io_batch;
mod report;
mod request;

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use super::settings;
use crate::engine::{render_unified_diff, DiffSkipReason, FormatOptions, FormatRequest, RuleMeta};

pub use report::StatsFormat;

/// 成功（`--check` 模式下表示全部输入无需改动）。
pub const EXIT_OK: i32 = 0;
/// `--check` 模式下检测到至少一个输入需要排版。
pub const EXIT_CHECK_FAILED: i32 = 1;
/// 参数错误、互斥冲突、IO/编码失败、安全策略拒绝或引擎错误。
pub const EXIT_ERROR: i32 = 2;

/// `--rules` 的基础模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesMode {
    All,
    Defaults,
    None,
}

/// 解析后的命令行选项。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cli {
    pub stdin: bool,
    pub inputs: Vec<PathBuf>,
    pub output: Option<PathBuf>,
    pub check: bool,
    pub diff: bool,
    pub stats: Option<StatsFormat>,
    pub in_place: bool,
    pub extensions: Vec<String>,
    pub rules_mode: Option<RulesMode>,
    pub enable: Vec<String>,
    pub disable: Vec<String>,
    pub preset: Option<String>,
    pub no_config: bool,
    pub help: bool,
}

impl Cli {
    /// 是否进入非交互模式：只要指定了任一输入/输出或校验/批处理开关即生效。
    pub fn wants_non_interactive(&self) -> bool {
        self.stdin
            || !self.inputs.is_empty()
            || self.output.is_some()
            || self.check
            || self.diff
            || self.stats.is_some()
            || self.in_place
            || !self.extensions.is_empty()
    }

    /// 校验参数组合是否合法；冲突时返回人类可读错误（对应退出码 2）。
    pub fn validate(&self) -> Result<(), String> {
        if self.help || !self.wants_non_interactive() {
            return Ok(());
        }
        if self.stdin && !self.inputs.is_empty() {
            return Err("--stdin 不能与 --input 或位置输入路径同时使用".to_string());
        }
        if self.in_place && self.stdin {
            return Err("--in-place 不能与 --stdin 同时使用".to_string());
        }
        if self.in_place && self.output.is_some() {
            return Err("--in-place 不能与 --output 同时使用".to_string());
        }
        if self.in_place && self.inputs.is_empty() {
            return Err("--in-place 需要至少指定一个输入文件或目录".to_string());
        }
        if self.check && self.output.is_some() {
            return Err("--check 不能与 --output 同时使用".to_string());
        }
        if self.check && self.in_place {
            return Err("--check 不能与 --in-place 同时使用".to_string());
        }
        if self.diff && self.output.is_some() {
            return Err("--diff 不能与 --output 同时使用".to_string());
        }
        if self.output.is_some() && self.inputs.len() > 1 {
            return Err("--output 仅支持单个输入文件或 --stdin".to_string());
        }
        if (self.check || self.diff || self.stats.is_some() || !self.extensions.is_empty())
            && !self.stdin
            && self.inputs.is_empty()
            && self.output.is_none()
        {
            return Err(
                "未指定输入来源（请使用 --stdin、--input <路径> 或直接传入文件/目录路径）"
                    .to_string(),
            );
        }
        Ok(())
    }
}

/// 返回 `--help` 文本；交互参数之外的用法都在这里说明。
pub fn usage() -> &'static str {
    "用法：copypolish-tui [选项] [文件或目录...]

默认（无以下输入输出或校验参数时）启动交互式终端界面。

非交互输入与批处理：
  --stdin                     从标准输入读取文本
  --input <路径>              添加输入文件或目录（可多次使用，也可直接作为位置参数）
  --output <路径>             将单个输入的结果写入文件（缺省写到标准输出）
  --in-place, -i              就地原子写回有改动的文件（无改动不改 mtime；拒绝符号链接）
  --ext <扩展名列表>           覆盖目录遍历默认扩展名白名单（逗号分隔或多次使用；
                              默认：md,markdown,mdx,txt,rst,adoc,tex）

校验、差异与统计：
  --check                     校验模式：不写正文；有改动退出码 1，无改动退出码 0，stderr 输出摘要
  --diff                      输出标准 unified diff 到 stdout（可与 --check / --stats 组合）
  --stats[=<text|json>]       输出按规则汇总的命中统计（默认 text）
  --stats-format <text|json>  指定 --stats 输出格式（text 或 json）
                              输出流规则：无正文且无 --diff 时写 stdout（便于管道接 jq）；
                              与正文输出或 --diff 共存时写 stderr

规则选择（仅影响本次运行）：
  --rules <all|defaults|none> 指定基础规则集，覆盖共享设置
  --enable <key>              在基础集之上追加启用规则（可多次使用）
  --disable <key>             从基础集移除规则（可多次使用）

工作流预设：
  --preset <copywriting|pdf-cleaning|technical-docs>
                              应用内置预设作为基础规则选择；随后仍可用
                              --rules/--enable/--disable 进行微调。当前不展开
                              自定义替换与简繁转换。

其它：
  --no-config                 不读取也不写入共享的 rules.yaml
  --help, -h                  显示本帮助

退出码：
  0  成功（--check 模式下表示全部输入无需改动）
  1  --check 模式下检测到至少一个输入需要排版
  2  参数错误、互斥冲突、IO/UTF-8 错误、符号链接拒绝或引擎错误

示例：
  printf '在LeanCloud上，花了5000元' | copypolish-tui --stdin --no-config
  copypolish-tui --input article.md --output formatted.md --preset pdf-cleaning
  copypolish-tui --check --diff docs/
  copypolish-tui --check --stats=json docs/
  copypolish-tui --in-place docs/ README.md
"
}

fn take_value<'a>(flag: &str, value: Option<&'a String>) -> Result<&'a str, String> {
    value
        .map(String::as_str)
        .ok_or_else(|| format!("{flag} 缺少取值"))
}

fn parse_rules_mode(value: &str) -> Result<RulesMode, String> {
    match value {
        "all" => Ok(RulesMode::All),
        "defaults" | "default" => Ok(RulesMode::Defaults),
        "none" => Ok(RulesMode::None),
        other => Err(format!(
            "--rules 仅接受 all、defaults 或 none，收到：{other}"
        )),
    }
}

fn parse_stats_format(value: &str) -> Result<StatsFormat, String> {
    match value {
        "text" => Ok(StatsFormat::Text),
        "json" => Ok(StatsFormat::Json),
        other => Err(format!("--stats-format 仅接受 text 或 json，收到：{other}")),
    }
}

fn push_extensions(target: &mut Vec<String>, raw: &str) -> Result<(), String> {
    let mut added = 0usize;
    for part in raw.split(',') {
        let cleaned = part.trim().trim_start_matches('.').to_ascii_lowercase();
        if !cleaned.is_empty() {
            target.push(cleaned);
            added += 1;
        }
    }
    if added == 0 {
        return Err("--ext 需要至少一个非空扩展名（例如 --ext md,txt）".to_string());
    }
    Ok(())
}

/// 解析命令行参数并执行互斥校验；失败时返回人类可读错误。
pub fn parse(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut values = args.iter();
    let mut positional_only = false;

    while let Some(arg) = values.next() {
        if positional_only {
            cli.inputs.push(PathBuf::from(arg));
            continue;
        }
        match arg.as_str() {
            "--" => positional_only = true,
            "--stdin" => cli.stdin = true,
            "--input" => cli
                .inputs
                .push(PathBuf::from(take_value("--input", values.next())?)),
            "--output" => {
                cli.output = Some(PathBuf::from(take_value("--output", values.next())?));
            }
            "--check" => cli.check = true,
            "--diff" => cli.diff = true,
            "--stats" => {
                if cli.stats.is_none() {
                    cli.stats = Some(StatsFormat::Text);
                }
            }
            "--stats-format" => {
                cli.stats = Some(parse_stats_format(take_value(
                    "--stats-format",
                    values.next(),
                )?)?);
            }
            "--in-place" | "-i" => cli.in_place = true,
            "--ext" => {
                push_extensions(&mut cli.extensions, take_value("--ext", values.next())?)?;
            }
            "--rules" => {
                cli.rules_mode = Some(parse_rules_mode(take_value("--rules", values.next())?)?);
            }
            "--enable" => cli
                .enable
                .push(take_value("--enable", values.next())?.to_string()),
            "--disable" => cli
                .disable
                .push(take_value("--disable", values.next())?.to_string()),
            "--preset" => cli.preset = Some(take_value("--preset", values.next())?.to_string()),
            "--no-config" => cli.no_config = true,
            "--help" | "-h" => cli.help = true,
            other => {
                if let Some(val) = other.strip_prefix("--stats=") {
                    cli.stats = Some(parse_stats_format(val)?);
                } else if let Some(val) = other.strip_prefix("--stats-format=") {
                    cli.stats = Some(parse_stats_format(val)?);
                } else if let Some(val) = other.strip_prefix("--ext=") {
                    push_extensions(&mut cli.extensions, val)?;
                } else if other.starts_with('-') {
                    return Err(format!("未知参数：{other}（使用 --help 查看用法）"));
                } else {
                    cli.inputs.push(PathBuf::from(other));
                }
            }
        }
    }

    cli.validate()?;
    Ok(cli)
}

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
/// 基础集优先级：显式 `--rules` > `--preset` > 共享设置的规则选择 > 默认规则；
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

fn resolve_request_config(
    cli: &Cli,
    stderr: &mut dyn Write,
) -> Result<request::ResolvedRequestConfig, String> {
    let rules = crate::engine::default_rules();
    for key in unknown_filter_keys(cli, &rules) {
        let _ = writeln!(stderr, "警告：未知的规则 key：{key}");
    }

    let shared_config = if cli.no_config {
        None
    } else {
        settings::load_shared(false)
    };
    let shared_selection = shared_config
        .as_ref()
        .map(|config| config.selection.clone());
    let empty_presets = Vec::new();
    let user_presets = shared_config
        .as_ref()
        .map(|config| config.user_presets.as_slice())
        .unwrap_or(&empty_presets);

    let (preset_selection, replacements, conversion) = match &cli.preset {
        Some(preset_name) => {
            let preset = request::resolve_preset(preset_name, user_presets, &rules, cli.no_config)?;
            (
                Some(preset.selection),
                preset.replacements,
                settings::normalize_conversion(preset.conversion),
            )
        }
        None => (None, Vec::new(), crate::engine::CharacterConversion::None),
    };
    Ok(request::ResolvedRequestConfig {
        selection: build_selection(cli, &rules, shared_selection, preset_selection),
        replacements,
        conversion,
    })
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

fn emit_unified_diff(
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

fn emit_reports(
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
        let has_body_stdout = !cli.check && !cli.diff && !cli.in_place && cli.output.is_none();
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
    let request_config = resolve_request_config(cli, stderr)?;
    let opts = FormatOptions {
        include_diff: false,
    };

    // 1) stdin 或无输入仅指定 --output（兼容原有行为）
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

    // 2) 文件 / 目录批处理
    let targets = io_batch::collect_targets(&cli.inputs, &cli.extensions, cli.in_place, stderr)?;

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
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::engine::RuleSelection;

    fn flags(args: &[&str]) -> Cli {
        let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        parse(&owned).expect("args should parse")
    }

    fn parse_err(args: &[&str]) -> String {
        let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        parse(&owned).expect_err("args should fail")
    }

    #[test]
    fn parses_all_supported_flags() {
        let cli = flags(&[
            "--input",
            "in.txt",
            "--output",
            "out.txt",
            "--rules",
            "all",
            "--enable",
            "k1",
            "--disable",
            "k2",
            "--preset",
            "pdf-cleaning",
            "--stats",
            "--no-config",
        ]);
        assert!(!cli.stdin);
        assert_eq!(cli.inputs, vec![PathBuf::from("in.txt")]);
        assert_eq!(cli.output.as_deref(), Some(std::path::Path::new("out.txt")));
        assert_eq!(cli.stats, Some(StatsFormat::Text));
        assert_eq!(cli.rules_mode, Some(RulesMode::All));
        assert_eq!(cli.enable, vec!["k1".to_string()]);
        assert_eq!(cli.disable, vec!["k2".to_string()]);
        assert_eq!(cli.preset.as_deref(), Some("pdf-cleaning"));
        assert!(cli.no_config);
        assert!(!cli.help);
    }

    #[test]
    fn parses_batch_check_diff_stats_and_ext_flags() {
        let cli = flags(&[
            "--check",
            "--diff",
            "--stats=json",
            "--ext",
            "md,txt",
            "--ext=.rst",
            "docs",
            "--",
            "-weird.md",
        ]);
        assert!(cli.check);
        assert!(cli.diff);
        assert_eq!(cli.stats, Some(StatsFormat::Json));
        assert_eq!(cli.extensions, vec!["md", "txt", "rst"]);
        assert_eq!(
            cli.inputs,
            vec![PathBuf::from("docs"), PathBuf::from("-weird.md")]
        );
    }

    #[test]
    fn rejects_invalid_and_conflicting_flags() {
        assert!(parse_err(&["--input"]).contains("--input"));
        assert!(parse_err(&["--rules", "sometimes"]).contains("all、defaults 或 none"));
        assert!(parse_err(&["--stats-format", "yaml"]).contains("text 或 json"));
        assert!(parse_err(&["--wat"]).contains("未知参数"));
        assert!(parse_err(&["--stdin", "--input", "a.md"]).contains("--stdin"));
        assert!(parse_err(&["--in-place", "--stdin"]).contains("--in-place"));
        assert!(parse_err(&["--in-place", "--output", "o.md", "a.md"]).contains("--output"));
        assert!(parse_err(&["--in-place"]).contains("至少指定一个"));
        assert!(parse_err(&["--check", "--in-place", "a.md"]).contains("--check"));
        assert!(parse_err(&["--check", "--output", "o.md", "a.md"]).contains("--check"));
        assert!(parse_err(&["--diff", "--output", "o.md", "a.md"]).contains("--diff"));
        assert!(parse_err(&["--output", "o.md", "a.md", "b.md"]).contains("--output"));
        assert!(parse_err(&["--check"]).contains("未指定输入来源"));
    }

    #[test]
    fn non_interactive_only_when_source_or_sink_given() {
        assert!(!flags(&[]).wants_non_interactive());
        assert!(flags(&["--stdin"]).wants_non_interactive());
        assert!(flags(&["--output", "o.txt"]).wants_non_interactive());
        assert!(flags(&["--check", "--stdin"]).wants_non_interactive());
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

        // --check --stats=json => JSON 到 stdout，摘要到 stderr，退出码 1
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

        // --check --diff --stats=json => unified diff 到 stdout，JSON 统计到 stderr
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
