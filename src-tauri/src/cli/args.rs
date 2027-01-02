//! CLI 命令行参数模型、解析、互斥校验与帮助文本。
//!
//! 仅使用标准库解析参数，不引入 clap。

use std::path::PathBuf;

use super::filter;
use super::report::StatsFormat;
use crate::engine::CharacterConversion;

/// `--rules` 的基础模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesMode {
    All,
    Defaults,
    None,
}

/// `--list-rules` / `--list-presets` 输出格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListFormat {
    Text,
    Json,
}

/// 解析后的命令行选项。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cli {
    pub stdin: bool,
    pub clipboard: bool,
    pub inputs: Vec<PathBuf>,
    pub output: Option<PathBuf>,
    pub check: bool,
    pub diff: bool,
    pub stats: Option<StatsFormat>,
    pub in_place: bool,
    pub extensions: Vec<String>,
    pub includes: Vec<String>,
    pub excludes: Vec<String>,
    pub no_ignore: bool,
    pub rules_mode: Option<RulesMode>,
    pub enable: Vec<String>,
    pub disable: Vec<String>,
    pub preset: Option<String>,
    pub conversion: Option<CharacterConversion>,
    pub config: Option<PathBuf>,
    pub no_config: bool,
    pub list_rules: Option<ListFormat>,
    pub list_presets: Option<ListFormat>,
    pub help: bool,
}

impl Cli {
    /// 是否进入非交互模式：只要指定了任一输入/输出、校验/批处理、剪贴板或列表查询开关即生效。
    pub fn wants_non_interactive(&self) -> bool {
        self.stdin
            || self.clipboard
            || !self.inputs.is_empty()
            || self.output.is_some()
            || self.check
            || self.diff
            || self.stats.is_some()
            || self.in_place
            || !self.extensions.is_empty()
            || !self.includes.is_empty()
            || !self.excludes.is_empty()
            || self.no_ignore
            || self.list_rules.is_some()
            || self.list_presets.is_some()
    }

    /// 是否处于只读列表查询模式（`--list-rules` / `--list-presets`）。
    pub fn is_list_mode(&self) -> bool {
        self.list_rules.is_some() || self.list_presets.is_some()
    }

    /// 校验参数组合是否合法；冲突时返回人类可读错误（对应退出码 2）。
    pub fn validate(&self) -> Result<(), String> {
        if self.help {
            return Ok(());
        }
        if self.config.is_some() && self.no_config {
            return Err("--config 不能与 --no-config 同时使用".to_string());
        }
        if self.list_rules.is_some() && self.list_presets.is_some() {
            return Err("--list-rules 不能与 --list-presets 同时使用".to_string());
        }
        if self.is_list_mode() {
            if self.stdin
                || self.clipboard
                || !self.inputs.is_empty()
                || self.output.is_some()
                || self.in_place
                || self.check
                || self.diff
                || self.stats.is_some()
                || !self.extensions.is_empty()
                || !self.includes.is_empty()
                || !self.excludes.is_empty()
                || self.no_ignore
            {
                return Err(
                    "--list-rules / --list-presets 为只读查询模式，不能与 --stdin、--input、--output、--in-place、--clipboard、--check、--diff、--stats、--ext、--include、--exclude 或 --no-ignore 同时使用"
                        .to_string(),
                );
            }
            return Ok(());
        }
        if !self.wants_non_interactive() {
            return Ok(());
        }
        if self.clipboard {
            if self.stdin {
                return Err("--clipboard 不能与 --stdin 同时使用".to_string());
            }
            if !self.inputs.is_empty() {
                return Err("--clipboard 不能与 --input 或位置输入路径同时使用".to_string());
            }
            if self.in_place {
                return Err("--clipboard 不能与 --in-place 同时使用".to_string());
            }
            if self.output.is_some() {
                return Err("--clipboard 不能与 --output 同时使用".to_string());
            }
            if !self.extensions.is_empty()
                || !self.includes.is_empty()
                || !self.excludes.is_empty()
                || self.no_ignore
            {
                return Err(
                    "--clipboard 不能与 --ext、--include、--exclude 或 --no-ignore 同时使用"
                        .to_string(),
                );
            }
            return Ok(());
        }
        if self.stdin && !self.inputs.is_empty() {
            return Err("--stdin 不能与 --input 或位置输入路径同时使用".to_string());
        }
        if self.stdin && (!self.includes.is_empty() || !self.excludes.is_empty() || self.no_ignore)
        {
            return Err("--stdin 不能与 --include、--exclude 或 --no-ignore 同时使用".to_string());
        }
        for pattern in &self.includes {
            filter::validate_glob("--include", pattern)?;
        }
        for pattern in &self.excludes {
            filter::validate_glob("--exclude", pattern)?;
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
        if (self.check
            || self.diff
            || self.stats.is_some()
            || !self.extensions.is_empty()
            || !self.includes.is_empty()
            || !self.excludes.is_empty()
            || self.no_ignore)
            && !self.stdin
            && self.inputs.is_empty()
            && self.output.is_none()
        {
            return Err(
                "未指定输入来源（请使用 --stdin、--clipboard、--input <路径> 或直接传入文件/目录路径）"
                    .to_string(),
            );
        }
        Ok(())
    }
}

/// 返回 `--help` 文本；交互参数之外的用法都在这里说明。
pub fn usage() -> &'static str {
    "用法：copypolish-tui [选项] [文件或目录...]

默认（无以下输入输出、剪贴板、校验或列表查询参数时）启动交互式终端界面。

非交互输入与批处理：
  --stdin                     从标准输入读取文本
  --clipboard                 读取系统纯文本剪贴板（1 MiB 上限）；单独使用时仅在有改动时回写，
                              配合 --check / --diff / --stats 时只检不回写
  --input <路径>              添加输入文件或目录（可多次使用，也可直接作为位置参数）
  --output <路径>             将单个输入的结果写入文件（缺省写到标准输出）
  --in-place, -i              就地原子写回有改动的文件（无改动不改 mtime；拒绝符号链接）
  --ext <扩展名列表>           覆盖目录遍历默认扩展名白名单（逗号分隔或多次使用；
                              默认：md,markdown,mdx,txt,rst,adoc,tex,typ）
  --include <GLOB>            目录遍历时仅保留匹配相对路径的文件（可多次使用）
  --exclude <GLOB>            目录遍历时排除匹配的相对路径或目录（可多次使用）
  --no-ignore                 目录遍历时不自动读取 .gitignore 与 .copypolishignore

校验、差异与统计：
  --check                     校验模式：不写正文；有改动退出码 1，无改动退出码 0，stderr 输出摘要
  --diff                      输出标准 unified diff 到 stdout（可与 --check / --stats 组合）
  --stats[=<text|json>]       输出按规则汇总的命中统计（默认 text）
  --stats-format <text|json>  指定 --stats 输出格式（text 或 json）
                              输出流规则：无正文且无 --diff 时写 stdout（便于管道接 jq）；
                              与正文输出或 --diff 共存时写 stderr

规则、预设与转换（优先级：显式参数 > --preset > --config/共享 rules.yaml > 默认）：
  --rules <all|defaults|none> 指定基础规则集，覆盖预设与配置文件中的规则选择
  --enable <key>              在基础集之上追加启用规则（可多次使用）
  --disable <key>             从基础集移除规则（可多次使用）
  --preset <名称>             应用内置预设（copywriting / pdf-cleaning / technical-docs）
                              或配置中的用户自定义预设，完整展开规则、自定义替换与简繁转换
  --conversion <模式>         覆盖简繁转换模式（none|t2s|s2t|s2tw|tw2s|s2twp|tw2sp|s2hk|hk2s）；
                              未启用简繁转换特性时传入非 none 值报错退出 2

配置与只读查询：
  --config <路径>             显式加载项目级 rules.yaml（拒绝符号链接，缺失或非法直接报错退出 2）
  --no-config                 不读取也不写入共享的 rules.yaml（与 --config 互斥）
  --list-rules[=<text|json>]  列出全部已注册规则元数据后退出 0
  --list-presets[=<text|json>] 列出内置与配置中的自定义预设后退出 0
  --help, -h                  显示本帮助

退出码：
  0  成功（--check 模式下表示全部输入无需改动）
  1  --check 模式下检测到至少一个输入需要排版
  2  参数错误、互斥冲突、配置/IO/UTF-8 错误、符号链接拒绝或引擎错误

示例：
  printf '在LeanCloud上，花了5000元' | copypolish-tui --stdin --no-config
  copypolish-tui --input article.md --output formatted.md --preset pdf-cleaning
  copypolish-tui --config ./rules.yaml --check --diff docs/
  copypolish-tui --stdin --conversion s2twp --no-config
  copypolish-tui --clipboard
  copypolish-tui --list-rules=json
  copypolish-tui --list-presets --config ./rules.yaml
"
}

/// 返回独立轻量 CLI（`copypolish`）的 `--help` 文本。
pub fn usage_cli() -> &'static str {
    "用法：copypolish [选项] [文件或目录...]

纯命令行轻量二进制（不包含交互式终端界面；如需 TUI 请使用 copypolish-tui）。

输入与批处理：
  --stdin                     从标准输入读取文本
  --clipboard                 读取系统纯文本剪贴板（1 MiB 上限）；单独使用时仅在有改动时回写，
                              配合 --check / --diff / --stats 时只检不回写
  --input <路径>              添加输入文件或目录（可多次使用，也可直接作为位置参数）
  --output <路径>             将单个输入的结果写入文件（缺省写到标准输出）
  --in-place, -i              就地原子写回有改动的文件（无改动不改 mtime；拒绝符号链接）
  --ext <扩展名列表>           覆盖目录遍历默认扩展名白名单（逗号分隔或多次使用；
                              默认：md,markdown,mdx,txt,rst,adoc,tex,typ）
  --include <GLOB>            目录遍历时仅保留匹配相对路径的文件（可多次使用）
  --exclude <GLOB>            目录遍历时排除匹配的相对路径或目录（可多次使用）
  --no-ignore                 目录遍历时不自动读取 .gitignore 与 .copypolishignore

校验、差异与统计：
  --check                     校验模式：不写正文；有改动退出码 1，无改动退出码 0，stderr 输出摘要
  --diff                      输出标准 unified diff 到 stdout（可与 --check / --stats 组合）
  --stats[=<text|json>]       输出按规则汇总的命中统计（默认 text）
  --stats-format <text|json>  指定 --stats 输出格式（text 或 json）
                              输出流规则：无正文且无 --diff 时写 stdout（便于管道接 jq）；
                              与正文输出或 --diff 共存时写 stderr

规则、预设与转换（优先级：显式参数 > --preset > --config/共享 rules.yaml > 默认）：
  --rules <all|defaults|none> 指定基础规则集，覆盖预设与配置文件中的规则选择
  --enable <key>              在基础集之上追加启用规则（可多次使用）
  --disable <key>             从基础集移除规则（可多次使用）
  --preset <名称>             应用内置预设（copywriting / pdf-cleaning / technical-docs）
                              或配置中的用户自定义预设，完整展开规则、自定义替换与简繁转换
  --conversion <模式>         覆盖简繁转换模式（none|t2s|s2t|s2tw|tw2s|s2twp|tw2sp|s2hk|hk2s）；
                              未启用简繁转换特性时传入非 none 值报错退出 2

配置与只读查询：
  --config <路径>             显式加载项目级 rules.yaml（拒绝符号链接，缺失或非法直接报错退出 2）
  --no-config                 不读取也不写入共享的 rules.yaml（与 --config 互斥）
  --list-rules[=<text|json>]  列出全部已注册规则元数据后退出 0
  --list-presets[=<text|json>] 列出内置与配置中的自定义预设后退出 0
  --help, -h                  显示本帮助

退出码：
  0  成功（--check 模式下表示全部输入无需改动）
  1  --check 模式下检测到至少一个输入需要排版
  2  参数错误、互斥冲突、配置/IO/UTF-8 错误、符号链接拒绝或引擎错误

示例：
  printf '在LeanCloud上，花了5000元' | copypolish --stdin --no-config
  copypolish --input article.md --output formatted.md --preset pdf-cleaning
  copypolish --config ./rules.yaml --check --diff docs/
  copypolish --stdin --conversion s2twp --no-config
  copypolish --clipboard
  copypolish --list-rules=json
  copypolish --list-presets --config ./rules.yaml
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

fn parse_list_format(flag: &str, value: &str) -> Result<ListFormat, String> {
    match value {
        "text" => Ok(ListFormat::Text),
        "json" => Ok(ListFormat::Json),
        other => Err(format!("{flag} 仅接受 text 或 json，收到：{other}")),
    }
}

pub(super) fn parse_conversion(value: &str) -> Result<CharacterConversion, String> {
    match value {
        "none" => Ok(CharacterConversion::None),
        "t2s" => Ok(CharacterConversion::TraditionalToSimplified),
        "s2t" => Ok(CharacterConversion::SimplifiedToTraditional),
        "s2tw" => Ok(CharacterConversion::SimplifiedToTaiwan),
        "tw2s" => Ok(CharacterConversion::TaiwanToSimplified),
        "s2twp" => Ok(CharacterConversion::SimplifiedToTaiwanWithPhrases),
        "tw2sp" => Ok(CharacterConversion::TaiwanToSimplifiedWithPhrases),
        "s2hk" => Ok(CharacterConversion::SimplifiedToHongKong),
        "hk2s" => Ok(CharacterConversion::HongKongToSimplified),
        other => Err(format!(
            "--conversion 仅接受 none、t2s、s2t、s2tw、tw2s、s2twp、tw2sp、s2hk 或 hk2s，收到：{other}"
        )),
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
            "--clipboard" => cli.clipboard = true,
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
            "--include" => {
                cli.includes
                    .push(take_value("--include", values.next())?.to_string());
            }
            "--exclude" => {
                cli.excludes
                    .push(take_value("--exclude", values.next())?.to_string());
            }
            "--no-ignore" => cli.no_ignore = true,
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
            "--conversion" => {
                cli.conversion = Some(parse_conversion(take_value(
                    "--conversion",
                    values.next(),
                )?)?);
            }
            "--config" => {
                cli.config = Some(PathBuf::from(take_value("--config", values.next())?));
            }
            "--no-config" => cli.no_config = true,
            "--list-rules" => cli.list_rules = Some(ListFormat::Text),
            "--list-presets" => cli.list_presets = Some(ListFormat::Text),
            "--help" | "-h" => cli.help = true,
            other => {
                if let Some(val) = other.strip_prefix("--stats=") {
                    cli.stats = Some(parse_stats_format(val)?);
                } else if let Some(val) = other.strip_prefix("--stats-format=") {
                    cli.stats = Some(parse_stats_format(val)?);
                } else if let Some(val) = other.strip_prefix("--ext=") {
                    push_extensions(&mut cli.extensions, val)?;
                } else if let Some(val) = other.strip_prefix("--include=") {
                    cli.includes.push(val.to_string());
                } else if let Some(val) = other.strip_prefix("--exclude=") {
                    cli.excludes.push(val.to_string());
                } else if let Some(val) = other.strip_prefix("--config=") {
                    if val.is_empty() {
                        return Err("--config 缺少取值".to_string());
                    }
                    cli.config = Some(PathBuf::from(val));
                } else if let Some(val) = other.strip_prefix("--conversion=") {
                    cli.conversion = Some(parse_conversion(val)?);
                } else if let Some(val) = other.strip_prefix("--preset=") {
                    if val.is_empty() {
                        return Err("--preset 缺少取值".to_string());
                    }
                    cli.preset = Some(val.to_string());
                } else if let Some(val) = other.strip_prefix("--list-rules=") {
                    cli.list_rules = Some(parse_list_format("--list-rules", val)?);
                } else if let Some(val) = other.strip_prefix("--list-presets=") {
                    cli.list_presets = Some(parse_list_format("--list-presets", val)?);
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

#[cfg(test)]
mod tests {
    use super::*;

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
            "--conversion",
            "s2twp",
            "--config",
            "project.yaml",
            "--stats",
        ]);
        assert!(!cli.stdin);
        assert!(!cli.clipboard);
        assert_eq!(cli.inputs, vec![PathBuf::from("in.txt")]);
        assert_eq!(cli.output.as_deref(), Some(std::path::Path::new("out.txt")));
        assert_eq!(cli.stats, Some(StatsFormat::Text));
        assert_eq!(cli.rules_mode, Some(RulesMode::All));
        assert_eq!(cli.enable, vec!["k1".to_string()]);
        assert_eq!(cli.disable, vec!["k2".to_string()]);
        assert_eq!(cli.preset.as_deref(), Some("pdf-cleaning"));
        assert_eq!(
            cli.conversion,
            Some(CharacterConversion::SimplifiedToTaiwanWithPhrases)
        );
        assert_eq!(
            cli.config.as_deref(),
            Some(std::path::Path::new("project.yaml"))
        );
        assert!(!cli.no_config);
        assert!(!cli.help);
    }

    #[test]
    fn parses_batch_check_diff_stats_and_equals_forms() {
        let cli = flags(&[
            "--check",
            "--diff",
            "--stats=json",
            "--ext",
            "md,txt",
            "--ext=.rst",
            "--config=rules.yaml",
            "--conversion=tw2sp",
            "--preset=copywriting",
            "docs",
            "--",
            "-weird.md",
        ]);
        assert!(cli.check);
        assert!(cli.diff);
        assert_eq!(cli.stats, Some(StatsFormat::Json));
        assert_eq!(cli.extensions, vec!["md", "txt", "rst"]);
        assert_eq!(
            cli.config.as_deref(),
            Some(std::path::Path::new("rules.yaml"))
        );
        assert_eq!(
            cli.conversion,
            Some(CharacterConversion::TaiwanToSimplifiedWithPhrases)
        );
        assert_eq!(cli.preset.as_deref(), Some("copywriting"));
        assert_eq!(
            cli.inputs,
            vec![PathBuf::from("docs"), PathBuf::from("-weird.md")]
        );
    }

    #[test]
    fn parses_list_and_clipboard_flags() {
        assert_eq!(flags(&["--list-rules"]).list_rules, Some(ListFormat::Text));
        assert_eq!(
            flags(&["--list-rules=json"]).list_rules,
            Some(ListFormat::Json)
        );
        assert_eq!(
            flags(&["--list-presets"]).list_presets,
            Some(ListFormat::Text)
        );
        assert_eq!(
            flags(&["--list-presets=json", "--config", "a.yaml"]).list_presets,
            Some(ListFormat::Json)
        );
        let clip = flags(&["--clipboard", "--check", "--diff", "--stats=json"]);
        assert!(clip.clipboard);
        assert!(clip.wants_non_interactive());
    }

    #[test]
    fn rejects_invalid_and_conflicting_flags() {
        assert!(parse_err(&["--input"]).contains("--input"));
        assert!(parse_err(&["--config"]).contains("--config"));
        assert!(parse_err(&["--config="]).contains("--config"));
        assert!(parse_err(&["--conversion"]).contains("--conversion"));
        assert!(parse_err(&["--conversion", "bogus"]).contains("--conversion"));
        assert!(parse_err(&["--rules", "sometimes"]).contains("all、defaults 或 none"));
        assert!(parse_err(&["--stats-format", "yaml"]).contains("text 或 json"));
        assert!(parse_err(&["--list-rules=yaml"]).contains("--list-rules"));
        assert!(parse_err(&["--list-presets=yaml"]).contains("--list-presets"));
        assert!(parse_err(&["--wat"]).contains("未知参数"));
        assert!(parse_err(&["--config", "a.yaml", "--no-config"]).contains("--config"));
        assert!(parse_err(&["--list-rules", "--list-presets"]).contains("--list-rules"));
        assert!(parse_err(&["--list-rules", "--stdin"]).contains("只读查询模式"));
        assert!(parse_err(&["--list-presets", "--clipboard"]).contains("只读查询模式"));
        assert!(parse_err(&["--list-presets", "--input", "a.md"]).contains("只读查询模式"));
        assert!(parse_err(&["--list-rules", "--output", "o.md"]).contains("只读查询模式"));
        assert!(parse_err(&["--list-rules", "--in-place", "a.md"]).contains("只读查询模式"));
        assert!(parse_err(&["--clipboard", "--stdin"]).contains("--clipboard"));
        assert!(parse_err(&["--clipboard", "--input", "a.md"]).contains("--clipboard"));
        assert!(parse_err(&["--clipboard", "a.md"]).contains("--clipboard"));
        assert!(parse_err(&["--clipboard", "--in-place"]).contains("--clipboard"));
        assert!(parse_err(&["--clipboard", "--output", "o.md"]).contains("--clipboard"));
        assert!(parse_err(&["--stdin", "--input", "a.md"]).contains("--stdin"));
        assert!(parse_err(&["--in-place", "--stdin"]).contains("--in-place"));
        assert!(parse_err(&["--in-place", "--output", "o.md", "a.md"]).contains("--output"));
        assert!(parse_err(&["--in-place"]).contains("至少指定一个"));
        assert!(parse_err(&["--check", "--in-place", "a.md"]).contains("--check"));
        assert!(parse_err(&["--check", "--output", "o.md", "a.md"]).contains("--check"));
        assert!(parse_err(&["--diff", "--output", "o.md", "a.md"]).contains("--diff"));
        assert!(parse_err(&["--output", "o.md", "a.md", "b.md"]).contains("--output"));
        assert!(parse_err(&["--check"]).contains("未指定输入来源"));
        assert!(parse_err(&["--include", "", "docs"]).contains("--include"));
        assert!(parse_err(&["--exclude=[unclosed", "docs"]).contains("--exclude"));
        assert!(parse_err(&["--stdin", "--exclude", "*.md"]).contains("--stdin"));
        assert!(parse_err(&["--clipboard", "--no-ignore"]).contains("--clipboard"));
        assert!(parse_err(&["--list-rules", "--include", "*.md"]).contains("只读查询模式"));
        assert!(parse_err(&["--no-ignore"]).contains("未指定输入来源"));
    }

    #[test]
    fn parses_include_exclude_and_no_ignore_flags() {
        let cli = flags(&[
            "--check",
            "--include",
            "docs/**/*.md",
            "--include=*.typ",
            "--exclude",
            "archive/**",
            "--exclude=*.generated.md",
            "--no-ignore",
            "docs",
        ]);
        assert_eq!(cli.includes, vec!["docs/**/*.md", "*.typ"]);
        assert_eq!(cli.excludes, vec!["archive/**", "*.generated.md"]);
        assert!(cli.no_ignore);
        assert!(cli.wants_non_interactive());
    }

    #[test]
    fn non_interactive_only_when_source_sink_or_list_given() {
        assert!(!flags(&[]).wants_non_interactive());
        assert!(!flags(&["--config", "a.yaml"]).wants_non_interactive());
        assert!(flags(&["--stdin"]).wants_non_interactive());
        assert!(flags(&["--clipboard"]).wants_non_interactive());
        assert!(flags(&["--output", "o.txt"]).wants_non_interactive());
        assert!(flags(&["--check", "--stdin"]).wants_non_interactive());
        assert!(flags(&["--list-rules"]).wants_non_interactive());
        assert!(flags(&["--list-presets"]).wants_non_interactive());
    }
}
