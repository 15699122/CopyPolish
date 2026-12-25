//! 纯 Rust 系统纯文本剪贴板读写抽象（零 Tauri 依赖，供桌面端与独立 CLI 共同复用）。
//!
//! 安全保证：
//! - 关闭 `arboard` 默认 `image-data` feature，避免引入图片编解码依赖；
//! - 定义 1 MiB 保护阈值，调用方在超限、空内容或非文本时不得回写剪贴板。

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

/// 基于纯文本 `arboard` 的系统剪贴板实现（`default-features = false`，无图片编解码依赖）。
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
