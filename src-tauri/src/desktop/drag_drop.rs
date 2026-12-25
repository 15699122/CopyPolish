//! 主窗口原生文件拖放处理（v0.9.0 阶段 2）。
//!
//! 安全边界：
//! - 仅在 Rust 侧直接处理 `WindowEvent::DragDrop`，不向前端暴露任何接受路径参数的读文件 command；
//! - 仅对 `main` 窗口生效；
//! - 悬停态事件仅在 `Enter` / `Leave` / `Drop` 时发送布尔值，绝不附带绝对路径，也不在高频 `Over` 中广播；
//! - 复用 `file_io::read_text_file` 校验：单文件、常规文件、拒绝符号链接/Windows reparse point、2 MiB + TOCTOU 上限与严格 UTF-8；
//! - 成功载荷仅包含文件基名（`fileName`）与文本内容，绝不泄露绝对路径。

use std::path::PathBuf;

use serde::Serialize;
use tauri::{DragDropEvent, Emitter, Window};

use crate::commands::{map_file_io_error, CommandErrorCode};
use crate::file_io;

/// 拖拽悬停态事件名（载荷仅含 `dragging: bool`，绝不含路径）。
pub const FILE_DRAG_HOVER_EVENT: &str = "file-drag-hover";

/// 拖放读取结果事件名（成功仅含基名与内容，失败仅含安全错误码与中文提示）。
pub const FILE_DROP_RESULT_EVENT: &str = "file-drop-result";

const MULTI_FILE_REJECT_MESSAGE: &str = "一次仅支持拖入单个纯文本文件。";

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileDragHoverPayload {
    pub dragging: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileDropResultPayload {
    pub ok: bool,
    pub content: Option<String>,
    pub file_name: Option<String>,
    pub error_code: Option<CommandErrorCode>,
    pub error_message: Option<String>,
}

impl FileDropResultPayload {
    fn ok(content: String, file_name: Option<String>) -> Self {
        Self {
            ok: true,
            content: Some(content),
            file_name,
            error_code: None,
            error_message: None,
        }
    }

    fn error(code: CommandErrorCode, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            content: None,
            file_name: None,
            error_code: Some(code),
            error_message: Some(message.into()),
        }
    }
}

/// 校验并读取拖入的路径列表。
///
/// - 空列表返回 `None`（静默忽略）；
/// - 多个路径显式拒绝，绝不静默取第一个；
/// - 单路径走 `file_io::read_text_file` 完整安全校验。
pub(crate) fn process_dropped_paths(paths: &[PathBuf]) -> Option<FileDropResultPayload> {
    if paths.is_empty() {
        return None;
    }
    if paths.len() > 1 {
        return Some(FileDropResultPayload::error(
            CommandErrorCode::FilePathUnsafe,
            MULTI_FILE_REJECT_MESSAGE,
        ));
    }

    match file_io::read_text_file(&paths[0]) {
        Ok((content, file_name)) => Some(FileDropResultPayload::ok(content, file_name)),
        Err(error) => {
            let mapped = map_file_io_error(error);
            Some(FileDropResultPayload::error(mapped.code, mapped.message))
        }
    }
}

/// 处理主窗口原生拖放事件。
pub fn handle_drag_drop_event(window: &Window, event: &DragDropEvent) {
    if window.label() != "main" {
        return;
    }

    match event {
        DragDropEvent::Enter { .. } => {
            let _ = window.emit(
                FILE_DRAG_HOVER_EVENT,
                FileDragHoverPayload { dragging: true },
            );
        }
        DragDropEvent::Over { .. } => {
            // 高频移动事件不重复广播，避免 IPC 抖动。
        }
        DragDropEvent::Leave => {
            let _ = window.emit(
                FILE_DRAG_HOVER_EVENT,
                FileDragHoverPayload { dragging: false },
            );
        }
        DragDropEvent::Drop { paths, .. } => {
            let _ = window.emit(
                FILE_DRAG_HOVER_EVENT,
                FileDragHoverPayload { dragging: false },
            );
            if paths.is_empty() {
                return;
            }
            let dropped_paths = paths.clone();
            let target_window = window.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Some(payload) = process_dropped_paths(&dropped_paths) {
                    let _ = target_window.emit(FILE_DROP_RESULT_EVENT, payload);
                }
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let counter = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "copypolish-dragdrop-{prefix}-{}-{nanos}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn empty_drop_paths_are_ignored() {
        assert_eq!(process_dropped_paths(&[]), None);
    }

    #[test]
    fn multiple_dropped_files_are_explicitly_rejected() {
        let dir = make_temp_dir("multi");
        let first = dir.join("a.txt");
        let second = dir.join("b.txt");
        fs::write(&first, "alpha").expect("write a");
        fs::write(&second, "beta").expect("write b");

        let payload = process_dropped_paths(&[first, second]).expect("should emit error");
        assert!(!payload.ok);
        assert!(payload.content.is_none());
        assert!(payload.file_name.is_none());
        assert_eq!(payload.error_code, Some(CommandErrorCode::FilePathUnsafe));
        assert_eq!(
            payload.error_message.as_deref(),
            Some(MULTI_FILE_REJECT_MESSAGE)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn single_valid_file_returns_content_and_basename_without_absolute_path() {
        let dir = make_temp_dir("valid-secret-folder");
        let file = dir.join("article.md");
        fs::write(&file, "你好世界\nCopyPolish").expect("write article");

        let payload = process_dropped_paths(&[file]).expect("should emit success");
        assert!(payload.ok);
        assert_eq!(payload.content.as_deref(), Some("你好世界\nCopyPolish"));
        assert_eq!(payload.file_name.as_deref(), Some("article.md"));
        assert!(payload.error_code.is_none());
        assert!(payload.error_message.is_none());

        let serialized = serde_json::to_string(&payload).expect("serialize payload");
        assert!(!serialized.contains("valid-secret-folder"));
        assert!(!serialized.contains(&dir.to_string_lossy().to_string()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_drop_is_rejected_without_leaking_path() {
        let dir = make_temp_dir("dir-drop-secret");
        let subdir = dir.join("folder");
        fs::create_dir(&subdir).expect("create subdir");

        let payload = process_dropped_paths(&[subdir]).expect("should emit error");
        assert!(!payload.ok);
        assert_eq!(payload.error_code, Some(CommandErrorCode::FilePathUnsafe));
        let serialized = serde_json::to_string(&payload).expect("serialize payload");
        assert!(!serialized.contains("dir-drop-secret"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn oversized_file_drop_is_rejected() {
        let dir = make_temp_dir("oversized");
        let file = dir.join("huge.txt");
        let bytes = vec![b'x'; (file_io::MAX_TEXT_FILE_BYTES as usize) + 1];
        fs::write(&file, &bytes).expect("write oversized");

        let payload = process_dropped_paths(&[file]).expect("should emit error");
        assert!(!payload.ok);
        assert_eq!(payload.error_code, Some(CommandErrorCode::FileTooLarge));
        assert!(payload
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("2 MiB"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_utf8_file_drop_is_rejected() {
        let dir = make_temp_dir("invalid-utf8");
        let file = dir.join("binary.bin");
        fs::write(&file, [0xff, 0xfe, 0x00, 0x80]).expect("write invalid utf8");

        let payload = process_dropped_paths(&[file]).expect("should emit error");
        assert!(!payload.ok);
        assert_eq!(payload.error_code, Some(CommandErrorCode::FileInvalidUtf8));
        assert!(payload
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("UTF-8"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_drop_is_rejected_on_unix() {
        use std::os::unix::fs::symlink;

        let dir = make_temp_dir("unix-symlink");
        let real = dir.join("real.txt");
        let link = dir.join("link.txt");
        fs::write(&real, "hello").expect("write real");
        symlink(&real, &link).expect("create symlink");

        let payload = process_dropped_paths(&[link]).expect("should emit error");
        assert!(!payload.ok);
        assert_eq!(payload.error_code, Some(CommandErrorCode::FilePathUnsafe));

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn junction_drop_is_rejected_on_windows() {
        use std::process::Command;

        let dir = make_temp_dir("win-junction");
        let real_dir = dir.join("real_dir");
        let junction_dir = dir.join("junction_dir");
        fs::create_dir(&real_dir).expect("create real_dir");
        let real_file = real_dir.join("note.txt");
        fs::write(&real_file, "hello").expect("write real_file");

        let status = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction_dir.to_string_lossy(),
                &real_dir.to_string_lossy(),
            ])
            .status()
            .expect("invoke mklink /J");
        assert!(status.success(), "mklink /J should succeed without admin");

        let through_junction = junction_dir.join("note.txt");
        let payload = process_dropped_paths(&[through_junction]).expect("should emit error");
        assert!(!payload.ok);
        assert_eq!(payload.error_code, Some(CommandErrorCode::FilePathUnsafe));

        let _ = fs::remove_dir(&junction_dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hover_payload_serializes_only_dragging_flag() {
        let json =
            serde_json::to_value(FileDragHoverPayload { dragging: true }).expect("serialize");
        assert_eq!(json, serde_json::json!({ "dragging": true }));
    }
}
