// file_io.rs
// =============================================================================
// 显式纯文本文件导入/导出（阶段 3C）：
// - 仅由 Rust 后端执行读写，不向前端暴露任意路径的 tauri-plugin-fs 权限；
// - 严格校验 UTF-8、2 MiB 文件大小上限、拒绝符号链接 / Windows reparse point；
// - 导出采用同目录临时文件 + sync_all + rename 原子替换，防止半写损坏；
// - 对外 DTO 仅返回文件基名，不泄露绝对路径或底层系统错误细节。
// =============================================================================

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 单次导入/导出纯文本文件最大字节数（2 MiB）。
pub const MAX_TEXT_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// 原生打开/保存文件对话框默认筛选的纯文本扩展名。
pub const TEXT_FILE_EXTENSIONS: &[&str] = &["md", "txt", "tex", "rst", "adoc", "markdown", "org"];

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportTextFileResult {
    pub cancelled: bool,
    pub content: Option<String>,
    pub file_name: Option<String>,
}

impl ImportTextFileResult {
    pub fn cancelled() -> Self {
        Self {
            cancelled: true,
            content: None,
            file_name: None,
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportTextFileResult {
    pub cancelled: bool,
    pub file_name: Option<String>,
}

impl ExportTextFileResult {
    pub fn cancelled() -> Self {
        Self {
            cancelled: true,
            file_name: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileIoError {
    TooLarge,
    InvalidUtf8,
    PathUnsafe,
    IoFailed(String),
}

fn is_symlink_or_reparse(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn reject_symlink_or_reparse(path: &Path) -> Result<(), FileIoError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_symlink_or_reparse(&metadata) => Err(FileIoError::PathUnsafe),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(FileIoError::IoFailed(error.to_string())),
    }
}

fn display_file_name(path: &Path) -> Option<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.to_string())
}

fn temporary_path_for(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("export.txt");
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let counter = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    target.with_file_name(format!(
        ".{file_name}.copypolish-tmp-{}-{timestamp}-{counter}",
        std::process::id()
    ))
}

#[cfg(unix)]
fn sync_directory(dir: &Path) {
    if let Ok(file) = fs::File::open(dir) {
        let _ = file.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_directory(_dir: &Path) {}

/// 安全读取纯文本文件：拒绝符号链接/reparse point、校验常规文件与 2 MiB 上限、严格 UTF-8 解码。
pub fn read_text_file(path: &Path) -> Result<(String, Option<String>), FileIoError> {
    let parent = path.parent().ok_or(FileIoError::PathUnsafe)?;
    let parent_meta = fs::symlink_metadata(parent).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            FileIoError::PathUnsafe
        } else {
            FileIoError::IoFailed(error.to_string())
        }
    })?;
    if is_symlink_or_reparse(&parent_meta) || !parent_meta.is_dir() {
        return Err(FileIoError::PathUnsafe);
    }

    let metadata =
        fs::symlink_metadata(path).map_err(|error| FileIoError::IoFailed(error.to_string()))?;
    if is_symlink_or_reparse(&metadata) || !metadata.is_file() {
        return Err(FileIoError::PathUnsafe);
    }
    if metadata.len() > MAX_TEXT_FILE_BYTES {
        return Err(FileIoError::TooLarge);
    }

    let file = fs::File::open(path).map_err(|error| FileIoError::IoFailed(error.to_string()))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_TEXT_FILE_BYTES) as usize);
    file.take(MAX_TEXT_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| FileIoError::IoFailed(error.to_string()))?;
    if bytes.len() as u64 > MAX_TEXT_FILE_BYTES {
        return Err(FileIoError::TooLarge);
    }

    let text = String::from_utf8(bytes).map_err(|_| FileIoError::InvalidUtf8)?;
    Ok((text, display_file_name(path)))
}

/// 原子写入纯文本文件：校验 2 MiB 上限、拒绝符号链接/reparse point，同目录临时文件落盘后替换。
pub fn write_text_file_atomic(path: &Path, content: &str) -> Result<Option<String>, FileIoError> {
    if content.len() as u64 > MAX_TEXT_FILE_BYTES {
        return Err(FileIoError::TooLarge);
    }

    let parent = path.parent().ok_or(FileIoError::PathUnsafe)?;
    let parent_meta = fs::symlink_metadata(parent).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            FileIoError::PathUnsafe
        } else {
            FileIoError::IoFailed(error.to_string())
        }
    })?;
    if is_symlink_or_reparse(&parent_meta) || !parent_meta.is_dir() {
        return Err(FileIoError::PathUnsafe);
    }

    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if is_symlink_or_reparse(&metadata) || !metadata.is_file() {
                return Err(FileIoError::PathUnsafe);
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(FileIoError::IoFailed(error.to_string())),
    }

    let tmp_path = temporary_path_for(path);
    reject_symlink_or_reparse(&tmp_path)?;

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .map_err(|error| FileIoError::IoFailed(error.to_string()))?;

    if let Err(error) = file.write_all(content.as_bytes()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(FileIoError::IoFailed(error.to_string()));
    }
    if let Err(error) = file.sync_all() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(FileIoError::IoFailed(error.to_string()));
    }
    drop(file);

    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(FileIoError::IoFailed(error.to_string()));
    }
    sync_directory(parent);
    Ok(display_file_name(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let counter = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "copypolish-{prefix}-{}-{nanos}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn write_and_read_roundtrip_and_atomic_overwrite_leaves_no_temp_files() {
        let dir = make_temp_dir("roundtrip");
        let target = dir.join("sample.md");

        let name = write_text_file_atomic(&target, "第一版内容").expect("first write");
        assert_eq!(name.as_deref(), Some("sample.md"));

        let (read_first, read_name) = read_text_file(&target).expect("first read");
        assert_eq!(read_first, "第一版内容");
        assert_eq!(read_name.as_deref(), Some("sample.md"));

        write_text_file_atomic(&target, "第二版覆盖内容").expect("overwrite write");
        let (read_second, _) = read_text_file(&target).expect("second read");
        assert_eq!(read_second, "第二版覆盖内容");

        let entries: Vec<String> = fs::read_dir(&dir)
            .expect("list dir")
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        assert_eq!(entries, vec!["sample.md".to_string()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_rejects_file_exceeding_two_mib() {
        let dir = make_temp_dir("read-too-large");
        let target = dir.join("oversized.txt");
        let payload = vec![b'a'; (MAX_TEXT_FILE_BYTES as usize) + 1];
        fs::write(&target, &payload).expect("write oversized file");

        assert_eq!(read_text_file(&target), Err(FileIoError::TooLarge));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_rejects_content_exceeding_two_mib() {
        let dir = make_temp_dir("write-too-large");
        let target = dir.join("oversized.txt");
        let payload = "a".repeat((MAX_TEXT_FILE_BYTES as usize) + 1);

        assert_eq!(
            write_text_file_atomic(&target, &payload),
            Err(FileIoError::TooLarge)
        );
        assert!(!target.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_rejects_invalid_utf8() {
        let dir = make_temp_dir("invalid-utf8");
        let target = dir.join("binary.txt");
        fs::write(&target, [0xff, 0xfe, 0x00, 0x80]).expect("write invalid utf8");

        assert_eq!(read_text_file(&target), Err(FileIoError::InvalidUtf8));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_and_write_reject_directory_target() {
        let dir = make_temp_dir("dir-target");
        let subdir = dir.join("nested");
        fs::create_dir(&subdir).expect("create subdir");

        assert_eq!(read_text_file(&subdir), Err(FileIoError::PathUnsafe));
        assert_eq!(
            write_text_file_atomic(&subdir, "content"),
            Err(FileIoError::PathUnsafe)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn read_and_write_reject_symlink_on_unix() {
        use std::os::unix::fs::symlink;

        let dir = make_temp_dir("unix-symlink");
        let real_file = dir.join("real.txt");
        let link_file = dir.join("link.txt");
        fs::write(&real_file, "hello").expect("write real file");
        symlink(&real_file, &link_file).expect("create symlink");

        assert_eq!(read_text_file(&link_file), Err(FileIoError::PathUnsafe));
        assert_eq!(
            write_text_file_atomic(&link_file, "new"),
            Err(FileIoError::PathUnsafe)
        );
        assert_eq!(fs::read_to_string(&real_file).expect("read real"), "hello");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn read_and_write_reject_reparse_point_junction_on_windows() {
        use std::process::Command;

        let dir = make_temp_dir("win-junction");
        let real_dir = dir.join("real_dir");
        let junction_dir = dir.join("junction_dir");
        fs::create_dir(&real_dir).expect("create real_dir");
        let real_file = real_dir.join("note.txt");
        fs::write(&real_file, "hello").expect("write real file");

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
        assert_eq!(
            read_text_file(&through_junction),
            Err(FileIoError::PathUnsafe)
        );
        assert_eq!(
            write_text_file_atomic(&through_junction, "overwrite"),
            Err(FileIoError::PathUnsafe)
        );
        assert_eq!(fs::read_to_string(&real_file).expect("read real"), "hello");

        let _ = fs::remove_dir(&junction_dir);
        let _ = fs::remove_dir_all(&dir);
    }
}
