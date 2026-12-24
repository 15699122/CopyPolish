//! CLI `--clipboard` 模式：读取系统纯文本剪贴板，按配置排版或校验。
//!
//! 复用 `desktop::clipboard_ops` 的 `arboard` 纯文本通道与 1 MiB 保护阈值，
//! 并对瞬态剪贴板锁争用（尤其是 Windows `OpenClipboard`）提供短重试。

use std::io::Write;
use std::thread;
use std::time::Duration;

use super::args::Cli;
use super::report;
use super::request::ResolvedRequestConfig;
use super::{emit_reports, emit_unified_diff, EXIT_OK};
use crate::desktop::clipboard_ops::{
    ArboardClipboard, ClipboardProvider, ClipboardReadError, MAX_CLIPBOARD_FORMAT_BYTES,
};
use crate::engine::{FormatOptions, FormatRequest};

const CLIPBOARD_RETRIES: usize = 5;
const CLIPBOARD_RETRY_DELAY_MS: u64 = 10;

/// 带短重试的 `arboard` 剪贴板包装，缓解 Windows 多进程剪贴板锁争用。
struct RetryArboardClipboard {
    inner: ArboardClipboard,
}

impl RetryArboardClipboard {
    fn new() -> Result<Self, String> {
        let mut last_err = None;
        for attempt in 0..CLIPBOARD_RETRIES {
            match ArboardClipboard::new() {
                Ok(inner) => return Ok(Self { inner }),
                Err(err) => {
                    last_err = Some(err);
                    if attempt + 1 < CLIPBOARD_RETRIES {
                        thread::sleep(Duration::from_millis(CLIPBOARD_RETRY_DELAY_MS));
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| "无法访问系统剪贴板".to_string()))
    }
}

impl ClipboardProvider for RetryArboardClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardReadError> {
        let mut last_err = None;
        for attempt in 0..CLIPBOARD_RETRIES {
            match self.inner.read_text() {
                Ok(text) => return Ok(text),
                Err(ClipboardReadError::ContentNotAvailable) => {
                    return Err(ClipboardReadError::ContentNotAvailable);
                }
                Err(ClipboardReadError::Os(err)) => {
                    last_err = Some(err);
                    if attempt + 1 < CLIPBOARD_RETRIES {
                        thread::sleep(Duration::from_millis(CLIPBOARD_RETRY_DELAY_MS));
                    }
                }
            }
        }
        Err(ClipboardReadError::Os(
            last_err.unwrap_or_else(|| "读取剪贴板失败".to_string()),
        ))
    }

    fn write_text(&mut self, text: &str) -> Result<(), String> {
        let mut last_err = None;
        for attempt in 0..CLIPBOARD_RETRIES {
            match self.inner.write_text(text) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = Some(err);
                    if attempt + 1 < CLIPBOARD_RETRIES {
                        thread::sleep(Duration::from_millis(CLIPBOARD_RETRY_DELAY_MS));
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| "写入剪贴板失败".to_string()))
    }
}

/// 使用系统剪贴板执行 `--clipboard` 模式。
pub(super) fn run_clipboard(
    cli: &Cli,
    request_config: &ResolvedRequestConfig,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<i32, String> {
    let mut provider = RetryArboardClipboard::new()?;
    run_clipboard_with_provider(cli, request_config, &mut provider, stdout, stderr)
}

/// 可注入 `ClipboardProvider` 的 `--clipboard` 核心逻辑（便于无桌面环境单测）。
pub(super) fn run_clipboard_with_provider<P: ClipboardProvider>(
    cli: &Cli,
    request_config: &ResolvedRequestConfig,
    provider: &mut P,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<i32, String> {
    let inspect_only = cli.check || cli.diff || cli.stats.is_some();

    let original = match provider.read_text() {
        Ok(text) => text,
        Err(ClipboardReadError::ContentNotAvailable) => {
            let _ = writeln!(stderr, "已跳过：剪贴板为空或非纯文本，未做修改。");
            if inspect_only {
                let empty_outcome = crate::engine::FormatOutcome {
                    text: String::new(),
                    diff: Some(Vec::new()),
                    diff_skipped: None,
                    rule_hits: Vec::new(),
                    request_hits: crate::engine::RequestHits::default(),
                    total_changes: 0,
                };
                let report_item =
                    report::FileReport::from_outcome("<clipboard>".to_string(), "", &empty_outcome);
                return emit_reports(cli, vec![report_item], stdout, stderr);
            }
            return Ok(EXIT_OK);
        }
        Err(ClipboardReadError::Os(err)) => return Err(err),
    };

    if original.len() > MAX_CLIPBOARD_FORMAT_BYTES {
        return Err(format!(
            "剪贴板文本超过 {} MiB 保护阈值（当前 {} 字节），已拒绝处理",
            MAX_CLIPBOARD_FORMAT_BYTES / (1024 * 1024),
            original.len()
        ));
    }

    if original.trim().is_empty() {
        let _ = writeln!(stderr, "已跳过：剪贴板内容为空，未做修改。");
        if inspect_only {
            let empty_outcome = crate::engine::FormatOutcome {
                text: original.clone(),
                diff: Some(Vec::new()),
                diff_skipped: None,
                rule_hits: Vec::new(),
                request_hits: crate::engine::RequestHits::default(),
                total_changes: 0,
            };
            let report_item = report::FileReport::from_outcome(
                "<clipboard>".to_string(),
                &original,
                &empty_outcome,
            );
            return emit_reports(cli, vec![report_item], stdout, stderr);
        }
        return Ok(EXIT_OK);
    }

    let request = FormatRequest {
        text: original.clone(),
        selection: request_config.selection.clone(),
        replacements: request_config.replacements.clone(),
        conversion: request_config.conversion,
    };
    let outcome = crate::engine::format_text_detailed(
        &request,
        &FormatOptions {
            include_diff: false,
        },
    )?;

    if inspect_only {
        if cli.diff {
            emit_unified_diff("<clipboard>", &original, &outcome.text, stdout, stderr)?;
        }
        let report_item =
            report::FileReport::from_outcome("<clipboard>".to_string(), &original, &outcome);
        return emit_reports(cli, vec![report_item], stdout, stderr);
    }

    if outcome.text == original {
        let _ = writeln!(stderr, "剪贴板内容无需修改。");
        return Ok(EXIT_OK);
    }

    provider.write_text(&outcome.text)?;
    let _ = writeln!(
        stderr,
        "已排版剪贴板内容（{} 处改动）。",
        outcome.total_changes
    );
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{CharacterConversion, RuleSelection};
    use crate::tui::cli::{parse, EXIT_CHECK_FAILED};

    struct MockClipboard {
        read_result: Result<String, ClipboardReadError>,
        write_count: usize,
        last_written: Option<String>,
    }

    impl MockClipboard {
        fn with_text(text: &str) -> Self {
            Self {
                read_result: Ok(text.to_string()),
                write_count: 0,
                last_written: None,
            }
        }

        fn with_error(err: ClipboardReadError) -> Self {
            Self {
                read_result: Err(err),
                write_count: 0,
                last_written: None,
            }
        }
    }

    impl ClipboardProvider for MockClipboard {
        fn read_text(&mut self) -> Result<String, ClipboardReadError> {
            self.read_result.clone()
        }

        fn write_text(&mut self, text: &str) -> Result<(), String> {
            self.write_count += 1;
            self.last_written = Some(text.to_string());
            Ok(())
        }
    }

    fn default_config() -> ResolvedRequestConfig {
        ResolvedRequestConfig {
            selection: RuleSelection::Defaults,
            replacements: Vec::new(),
            conversion: CharacterConversion::None,
        }
    }

    fn cli(args: &[&str]) -> Cli {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse(&owned).unwrap()
    }

    #[test]
    fn clipboard_formats_and_writes_back_only_when_changed() {
        let mut mock = MockClipboard::with_text("在GitHub上花了5000元");
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_clipboard_with_provider(
            &cli(&["--clipboard"]),
            &default_config(),
            &mut mock,
            &mut stdout,
            &mut stderr,
        )
        .unwrap();
        assert_eq!(code, EXIT_OK);
        assert_eq!(mock.write_count, 1);
        assert_eq!(
            mock.last_written.as_deref(),
            Some("在 GitHub 上花了 5000 元")
        );
        assert!(stdout.is_empty());

        // 无改动时不回写
        let mut clean = MockClipboard::with_text("在 GitHub 上花了 5000 元");
        let code2 = run_clipboard_with_provider(
            &cli(&["--clipboard"]),
            &default_config(),
            &mut clean,
            &mut stdout,
            &mut stderr,
        )
        .unwrap();
        assert_eq!(code2, EXIT_OK);
        assert_eq!(clean.write_count, 0);
    }

    #[test]
    fn clipboard_inspect_modes_never_write_back() {
        let mut mock = MockClipboard::with_text("在GitHub上");
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_clipboard_with_provider(
            &cli(&["--clipboard", "--check", "--diff", "--stats=json"]),
            &default_config(),
            &mut mock,
            &mut stdout,
            &mut stderr,
        )
        .unwrap();
        assert_eq!(code, EXIT_CHECK_FAILED);
        assert_eq!(mock.write_count, 0);
        assert!(String::from_utf8_lossy(&stdout).contains("+在 GitHub 上"));
    }

    #[test]
    fn clipboard_skips_empty_non_text_and_rejects_oversized() {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        let mut empty = MockClipboard::with_text("   \n\t ");
        assert_eq!(
            run_clipboard_with_provider(
                &cli(&["--clipboard"]),
                &default_config(),
                &mut empty,
                &mut stdout,
                &mut stderr,
            ),
            Ok(EXIT_OK)
        );
        assert_eq!(empty.write_count, 0);

        let mut non_text = MockClipboard::with_error(ClipboardReadError::ContentNotAvailable);
        assert_eq!(
            run_clipboard_with_provider(
                &cli(&["--clipboard"]),
                &default_config(),
                &mut non_text,
                &mut stdout,
                &mut stderr,
            ),
            Ok(EXIT_OK)
        );
        assert_eq!(non_text.write_count, 0);

        let oversized = "a".repeat(MAX_CLIPBOARD_FORMAT_BYTES + 1);
        let mut big = MockClipboard::with_text(&oversized);
        let err = run_clipboard_with_provider(
            &cli(&["--clipboard"]),
            &default_config(),
            &mut big,
            &mut stdout,
            &mut stderr,
        )
        .expect_err("oversized clipboard must fail");
        assert!(err.contains("1 MiB"), "got: {err}");
        assert_eq!(big.write_count, 0);
    }
}
