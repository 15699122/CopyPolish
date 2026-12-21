//! 显式单次剪贴板排版编排（后端直连纯文本 `arboard`，绝不后台监听）。
//!
//! 安全保证：
//! - 空/纯空白、非文本（图片/文件）、超 1 MiB、引擎报错或无改动时**绝不执行写回**；
//! - 事件与返回载荷只包含状态码、改动计数与固定提示，绝不包含剪贴板正文。

use serde::Serialize;

use crate::commands::{get_build_capabilities, map_engine_error};
use crate::engine::{self, CharacterConversion, FormatOptions, FormatRequest, RuleSelection};
use crate::user_settings::{UserSettings, DEFAULT_CLIPBOARD_TARGET};

/// 剪贴板大文本保护阈值（M3-2-D5）：1 MiB（UTF-8 字节）。
pub const MAX_CLIPBOARD_FORMAT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardReadError {
    /// 剪贴板为空或为非文本内容（图片、文件、HTML-only 等）。
    ContentNotAvailable,
    /// 系统剪贴板访问失败。
    Os(String),
}

/// 剪贴板读写抽象，便于在无桌面环境的单元测试中注入 Mock 并断言写次数。
pub trait ClipboardProvider {
    fn read_text(&mut self) -> Result<String, ClipboardReadError>;
    fn write_text(&mut self, text: &str) -> Result<(), String>;
}

/// 基于纯文本 `arboard` 的桌面端剪贴板实现（`default-features = false`，无图片编解码依赖）。
pub struct ArboardClipboard {
    inner: arboard::Clipboard,
}

impl ArboardClipboard {
    pub fn new() -> Result<Self, String> {
        arboard::Clipboard::new()
            .map(|inner| Self { inner })
            .map_err(|err| format!("无法访问系统剪贴板：{err}"))
    }
}

impl ClipboardProvider for ArboardClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardReadError> {
        self.inner.get_text().map_err(|err| match err {
            arboard::Error::ContentNotAvailable => ClipboardReadError::ContentNotAvailable,
            other => ClipboardReadError::Os(format!("读取剪贴板失败：{other}")),
        })
    }

    fn write_text(&mut self, text: &str) -> Result<(), String> {
        self.inner
            .set_text(text.to_string())
            .map_err(|err| format!("写入剪贴板失败：{err}"))
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardFormatStatus {
    Formatted,
    Unchanged,
    SkippedEmpty,
    SkippedNonText,
    SkippedTooLarge,
    Busy,
    Error,
}

/// 剪贴板排版结果 DTO（严禁包含正文或本地路径）。
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardFormatOutcome {
    pub status: ClipboardFormatStatus,
    pub total_changes: usize,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
}

impl ClipboardFormatOutcome {
    pub fn busy() -> Self {
        Self {
            status: ClipboardFormatStatus::Busy,
            total_changes: 0,
            message: "正在处理上一次剪贴板排版，请稍候。".to_string(),
            error_code: None,
        }
    }

    pub fn error(code: &str, message: impl Into<String>) -> Self {
        Self {
            status: ClipboardFormatStatus::Error,
            total_changes: 0,
            message: message.into(),
            error_code: Some(code.to_string()),
        }
    }
}

fn normalize_conversion(conversion: CharacterConversion) -> CharacterConversion {
    if get_build_capabilities().simplified_trad_conversion {
        conversion
    } else {
        CharacterConversion::None
    }
}

/// 将 `global_hotkey.target` 解析为统一的 `FormatRequest`。
/// 若目标自定义预设已被删除，返回 `(request, true)` 以安全回退至当前规则配置。
pub fn resolve_format_request(text: String, settings: &UserSettings) -> (FormatRequest, bool) {
    let target = settings.global_hotkey.target.as_str();
    if target != DEFAULT_CLIPBOARD_TARGET {
        if let Some(builtin) = engine::presets().into_iter().find(|p| p.key == target) {
            return (
                FormatRequest {
                    text,
                    selection: builtin.selection,
                    replacements: builtin.replacements,
                    conversion: normalize_conversion(builtin.conversion),
                },
                false,
            );
        }
        if let Some(name) = target.strip_prefix("user:") {
            if let Some(custom) = settings.user_presets.iter().find(|p| p.name == name) {
                let rules = engine::default_rules();
                let preset = custom.to_preset(&rules);
                return (
                    FormatRequest {
                        text,
                        selection: preset.selection,
                        replacements: preset.replacements,
                        conversion: normalize_conversion(preset.conversion),
                    },
                    false,
                );
            }
            return (current_request(text, settings), true);
        }
        return (current_request(text, settings), true);
    }
    (current_request(text, settings), false)
}

fn current_request(text: String, settings: &UserSettings) -> FormatRequest {
    let normalized_keys = engine::normalize_rule_keys(&settings.enabled);
    let selection = if settings.enabled.is_empty() {
        RuleSelection::Defaults
    } else {
        RuleSelection::Only {
            keys: normalized_keys,
        }
    };
    FormatRequest {
        text,
        selection,
        replacements: settings.replacements.clone(),
        conversion: normalize_conversion(settings.conversion),
    }
}

/// 单次读取 → 校验 → 格式化 → 仅在有改动时写回。
pub fn format_clipboard_once<P: ClipboardProvider>(
    provider: &mut P,
    settings: &UserSettings,
) -> ClipboardFormatOutcome {
    let text = match provider.read_text() {
        Ok(text) => text,
        Err(ClipboardReadError::ContentNotAvailable) => {
            return ClipboardFormatOutcome {
                status: ClipboardFormatStatus::SkippedNonText,
                total_changes: 0,
                message: "已跳过（剪贴板为空或非纯文本）。".to_string(),
                error_code: None,
            };
        }
        Err(ClipboardReadError::Os(_)) => {
            return ClipboardFormatOutcome::error(
                "clipboard_read_failed",
                "读取剪贴板失败，未做修改。",
            );
        }
    };

    if text.trim().is_empty() {
        return ClipboardFormatOutcome {
            status: ClipboardFormatStatus::SkippedEmpty,
            total_changes: 0,
            message: "已跳过（剪贴板内容为空）。".to_string(),
            error_code: None,
        };
    }

    if text.len() > MAX_CLIPBOARD_FORMAT_BYTES {
        return ClipboardFormatOutcome {
            status: ClipboardFormatStatus::SkippedTooLarge,
            total_changes: 0,
            message: "已跳过（剪贴板文本超过 1 MiB 保护阈值）。".to_string(),
            error_code: None,
        };
    }

    let (req, fell_back) = resolve_format_request(text.clone(), settings);
    let outcome = match engine::format_text_detailed(
        &req,
        &FormatOptions {
            include_diff: false,
        },
    ) {
        Ok(outcome) => outcome,
        Err(err) => {
            let mapped = map_engine_error(err);
            let code = serde_json::to_value(mapped.code)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_else(|| "internal".to_string());
            return ClipboardFormatOutcome::error(&code, mapped.message);
        }
    };

    if outcome.text == text {
        let suffix = if fell_back {
            "（目标预设已删除，已回退当前配置）"
        } else {
            ""
        };
        return ClipboardFormatOutcome {
            status: ClipboardFormatStatus::Unchanged,
            total_changes: 0,
            message: format!("无需修改{suffix}"),
            error_code: None,
        };
    }

    if provider.write_text(&outcome.text).is_err() {
        return ClipboardFormatOutcome::error(
            "clipboard_write_failed",
            "写回剪贴板失败，原内容未覆盖。",
        );
    }

    let suffix = if fell_back {
        "（目标预设已删除，已回退当前配置）"
    } else {
        ""
    };
    ClipboardFormatOutcome {
        status: ClipboardFormatStatus::Formatted,
        total_changes: outcome.total_changes as usize,
        message: format!("已排版（{} 处改动）{suffix}", outcome.total_changes),
        error_code: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ReplacementPair;
    use crate::user_settings::{GlobalHotkeySettings, UserPreset};

    struct MockClipboard {
        read_result: Result<String, ClipboardReadError>,
        write_count: usize,
        last_written: Option<String>,
        write_should_fail: bool,
    }

    impl MockClipboard {
        fn with_text(text: &str) -> Self {
            Self {
                read_result: Ok(text.to_string()),
                write_count: 0,
                last_written: None,
                write_should_fail: false,
            }
        }

        fn with_error(err: ClipboardReadError) -> Self {
            Self {
                read_result: Err(err),
                write_count: 0,
                last_written: None,
                write_should_fail: false,
            }
        }
    }

    impl ClipboardProvider for MockClipboard {
        fn read_text(&mut self) -> Result<String, ClipboardReadError> {
            self.read_result.clone()
        }

        fn write_text(&mut self, text: &str) -> Result<(), String> {
            self.write_count += 1;
            if self.write_should_fail {
                return Err("mock write error".to_string());
            }
            self.last_written = Some(text.to_string());
            Ok(())
        }
    }

    #[test]
    fn skips_empty_and_whitespace_without_writing() {
        let mut mock = MockClipboard::with_text("   \r\n\t ");
        let outcome = format_clipboard_once(&mut mock, &UserSettings::default());
        assert_eq!(outcome.status, ClipboardFormatStatus::SkippedEmpty);
        assert_eq!(mock.write_count, 0);
    }

    #[test]
    fn skips_non_text_content_without_writing() {
        let mut mock = MockClipboard::with_error(ClipboardReadError::ContentNotAvailable);
        let outcome = format_clipboard_once(&mut mock, &UserSettings::default());
        assert_eq!(outcome.status, ClipboardFormatStatus::SkippedNonText);
        assert_eq!(mock.write_count, 0);
    }

    #[test]
    fn skips_text_over_1mib_without_writing() {
        let big = "中".repeat((MAX_CLIPBOARD_FORMAT_BYTES / 3) + 1);
        assert!(big.len() > MAX_CLIPBOARD_FORMAT_BYTES);
        let mut mock = MockClipboard::with_text(&big);
        let outcome = format_clipboard_once(&mut mock, &UserSettings::default());
        assert_eq!(outcome.status, ClipboardFormatStatus::SkippedTooLarge);
        assert_eq!(mock.write_count, 0);
    }

    #[test]
    fn skips_write_when_output_is_unchanged() {
        let mut mock = MockClipboard::with_text("在 GitHub 上发布。");
        let outcome = format_clipboard_once(&mut mock, &UserSettings::default());
        assert_eq!(outcome.status, ClipboardFormatStatus::Unchanged);
        assert_eq!(outcome.total_changes, 0);
        assert_eq!(mock.write_count, 0);
    }

    #[test]
    fn formats_and_writes_once_when_changed() {
        let mut mock = MockClipboard::with_text("在GitHub上发布,耗时3秒");
        let outcome = format_clipboard_once(&mut mock, &UserSettings::default());
        assert_eq!(outcome.status, ClipboardFormatStatus::Formatted);
        assert!(outcome.total_changes > 0);
        assert_eq!(mock.write_count, 1);
        assert_eq!(
            mock.last_written.as_deref(),
            Some("在 GitHub 上发布，耗时 3 秒")
        );
    }

    #[test]
    fn supports_builtin_and_user_preset_targets_and_fallback() {
        let settings = UserSettings {
            user_presets: vec![UserPreset {
                name: "品牌替换".to_string(),
                enabled: vec![],
                replacements: vec![ReplacementPair {
                    from: "copypolish".to_string(),
                    to: "CopyPolish".to_string(),
                    active: true,
                    is_regex: false,
                }],
                conversion: Default::default(),
            }],
            global_hotkey: GlobalHotkeySettings {
                enabled: true,
                binding: "CtrlOrCmd+Alt+Shift+KeyF".to_string(),
                target: "user:品牌替换".to_string(),
            },
            ..UserSettings::default()
        };
        let mut mock = MockClipboard::with_text("使用 copypolish");
        let outcome = format_clipboard_once(&mut mock, &settings);
        assert_eq!(outcome.status, ClipboardFormatStatus::Formatted);
        assert_eq!(mock.last_written.as_deref(), Some("使用 CopyPolish"));

        let mut deleted_target = settings;
        deleted_target.global_hotkey.target = "user:已删除".to_string();
        let mut mock2 = MockClipboard::with_text("在GitHub上");
        let outcome2 = format_clipboard_once(&mut mock2, &deleted_target);
        assert_eq!(outcome2.status, ClipboardFormatStatus::Formatted);
        assert!(outcome2.message.contains("已回退当前配置"));
    }

    #[test]
    fn invalid_regex_returns_error_without_writing() {
        let settings = UserSettings {
            replacements: vec![ReplacementPair {
                from: "(".to_string(),
                to: "x".to_string(),
                active: true,
                is_regex: true,
            }],
            ..UserSettings::default()
        };
        let mut mock = MockClipboard::with_text("在GitHub上");
        let outcome = format_clipboard_once(&mut mock, &settings);
        assert_eq!(outcome.status, ClipboardFormatStatus::Error);
        assert_eq!(outcome.error_code.as_deref(), Some("invalid_regex"));
        assert_eq!(mock.write_count, 0);
    }

    #[test]
    fn write_failure_reports_safe_error() {
        let mut mock = MockClipboard::with_text("在GitHub上");
        mock.write_should_fail = true;
        let outcome = format_clipboard_once(&mut mock, &UserSettings::default());
        assert_eq!(outcome.status, ClipboardFormatStatus::Error);
        assert_eq!(
            outcome.error_code.as_deref(),
            Some("clipboard_write_failed")
        );
        assert_eq!(mock.write_count, 1);
    }
}
