//! CLI 批处理文件发现、二进制/符号链接保护与原子写入。
//!
//! - 目录递归遍历默认仅处理常见文档扩展名，跳过隐藏目录与构建产物目录；
//! - 目录遍历与 `--in-place` 均拒绝跟随符号链接及 Windows reparse point；
//! - `--in-place` 复用与 `user_settings.rs` 一致的安全写入语义：
//!   同目录唯一临时文件 (`create_new`) → 写入并 `sync_all` → 复核非链接 → `rename` 替换。

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::filter::{normalize_rel_path, DirFilter, IgnoreLayer};

/// 目录遍历默认处理的文档扩展名（大小写不敏感）。
pub const DEFAULT_BATCH_EXTENSIONS: &[&str] =
    &["md", "markdown", "mdx", "txt", "rst", "adoc", "tex", "typ"];

/// 目录遍历默认跳过的构建/依赖目录名。
const SKIPPED_DIR_NAMES: &[&str] = &["node_modules", "target", "dist"];

/// 二进制嗅探前缀字节数。
const BINARY_SNIFF_BYTES: usize = 8192;

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 解析后的单个输入文件目标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputTarget {
    pub path: PathBuf,
    /// `true` 表示来自目录递归遍历；`false` 表示用户显式指定的单文件。
    pub from_dir: bool,
}

/// 判断元数据是否指向符号链接或 Windows reparse point（含 NTFS junction / mount point）。
pub fn is_symlink_or_reparse_point(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

/// 使用 `symlink_metadata` 校验路径不是符号链接或 Windows reparse point。
pub fn reject_symlink_or_reparse(path: &Path, label: &str) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_symlink_or_reparse_point(&metadata) => Err(format!(
            "{label}不能是符号链接或重解析点：{}",
            path.display()
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("检查{label} {} 失败：{error}", path.display())),
    }
}

fn normalized_extensions(custom_exts: &[String]) -> BTreeSet<String> {
    if custom_exts.is_empty() {
        DEFAULT_BATCH_EXTENSIONS
            .iter()
            .map(|ext| (*ext).to_string())
            .collect()
    } else {
        custom_exts
            .iter()
            .map(|ext| ext.trim_start_matches('.').to_ascii_lowercase())
            .filter(|ext| !ext.is_empty())
            .collect()
    }
}

fn should_skip_dir_name(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIR_NAMES.contains(&name)
}

fn has_allowed_extension(path: &Path, allowed: &BTreeSet<String>) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| allowed.contains(&ext.to_ascii_lowercase()))
        .unwrap_or(false)
}

struct WalkContext<'a> {
    root: &'a Path,
    allowed_exts: &'a BTreeSet<String>,
    filter: &'a DirFilter,
}

fn walk_directory(
    ctx: &WalkContext<'_>,
    dir: &Path,
    ignore_layers: &mut Vec<IgnoreLayer>,
    out: &mut Vec<InputTarget>,
    seen: &mut BTreeSet<PathBuf>,
    stderr: &mut dyn Write,
) -> Result<(), String> {
    let pushed_layer = if ctx.filter.use_ignore_files {
        let rel_dir = dir
            .strip_prefix(ctx.root)
            .map(normalize_rel_path)
            .unwrap_or_default();
        if let Some(layer) = IgnoreLayer::load_for_dir(dir, rel_dir)? {
            ignore_layers.push(layer);
            true
        } else {
            false
        }
    } else {
        false
    };

    let result = (|| -> Result<(), String> {
        let entries = fs::read_dir(dir)
            .map_err(|error| format!("读取目录 {} 失败：{error}", dir.display()))?;
        let mut paths: Vec<PathBuf> = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("遍历目录 {} 失败：{error}", dir.display()))?;
            paths.push(entry.path());
        }
        paths.sort();

        for path in paths {
            let metadata = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(error) => {
                    return Err(format!("读取路径元数据 {} 失败：{error}", path.display()));
                }
            };
            if is_symlink_or_reparse_point(&metadata) {
                let _ = writeln!(stderr, "跳过符号链接/重解析点：{}", path.display());
                continue;
            }
            let rel_str = path
                .strip_prefix(ctx.root)
                .map(normalize_rel_path)
                .unwrap_or_default();
            if metadata.is_dir() {
                let dir_name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                if should_skip_dir_name(dir_name) {
                    continue;
                }
                if ctx.filter.is_excluded(&rel_str, true, ignore_layers) {
                    continue;
                }
                walk_directory(ctx, &path, ignore_layers, out, seen, stderr)?;
            } else if metadata.is_file() {
                if !has_allowed_extension(&path, ctx.allowed_exts) {
                    continue;
                }
                if ctx.filter.is_excluded(&rel_str, false, ignore_layers) {
                    continue;
                }
                if !ctx.filter.matches_include(&rel_str) {
                    continue;
                }
                if seen.insert(path.clone()) {
                    out.push(InputTarget {
                        path,
                        from_dir: true,
                    });
                }
            }
        }
        Ok(())
    })();

    if pushed_layer {
        ignore_layers.pop();
    }
    result
}

/// 收集并展开所有输入文件与目录目标。
///
/// - `--in-place` 模式下显式传入符号链接/重解析点直接返回错误；
/// - 只读模式下允许显式传入指向普通文件的符号链接，但不跟随符号链接目录；
/// - 目录遍历一律跳过符号链接、隐藏目录、`node_modules`/`target`/`dist` 及非白名单扩展名，
///   并应用 `.gitignore`/`.copypolishignore`（除非 `--no-ignore`）与 `--exclude`/`--include`；
/// - 用户显式传入的单文件路径不受 ignore 或 `--include`/`--exclude` 静默跳过。
pub fn collect_targets(
    inputs: &[PathBuf],
    custom_exts: &[String],
    filter: &DirFilter,
    in_place: bool,
    stderr: &mut dyn Write,
) -> Result<Vec<InputTarget>, String> {
    let allowed_exts = normalized_extensions(custom_exts);
    let mut targets = Vec::new();
    let mut seen = BTreeSet::new();

    for input in inputs {
        let sym_meta = fs::symlink_metadata(input)
            .map_err(|error| format!("读取输入文件 {} 失败：{error}", input.display()))?;

        if is_symlink_or_reparse_point(&sym_meta) {
            if in_place {
                return Err(format!(
                    "--in-place 拒绝修改符号链接或重解析点：{}",
                    input.display()
                ));
            }
            let target_meta = fs::metadata(input)
                .map_err(|error| format!("读取符号链接目标 {} 失败：{error}", input.display()))?;
            if target_meta.is_dir() {
                return Err(format!(
                    "拒绝遍历符号链接目录或重解析点目录：{}",
                    input.display()
                ));
            }
            if seen.insert(input.clone()) {
                targets.push(InputTarget {
                    path: input.clone(),
                    from_dir: false,
                });
            }
            continue;
        }

        if sym_meta.is_dir() {
            let ctx = WalkContext {
                root: input,
                allowed_exts: &allowed_exts,
                filter,
            };
            let mut ignore_layers = Vec::new();
            walk_directory(
                &ctx,
                input,
                &mut ignore_layers,
                &mut targets,
                &mut seen,
                stderr,
            )?;
        } else if sym_meta.is_file() {
            if seen.insert(input.clone()) {
                targets.push(InputTarget {
                    path: input.clone(),
                    from_dir: false,
                });
            }
        } else {
            return Err(format!("不支持的输入类型：{}", input.display()));
        }
    }

    Ok(targets)
}

fn looks_binary(bytes: &[u8]) -> bool {
    let prefix = &bytes[..bytes.len().min(BINARY_SNIFF_BYTES)];
    prefix.contains(&0)
}

/// 读取单个目标文件；目录遍历遇到二进制或非 UTF-8 文件时记录警告并跳过（返回 `Ok(None)`）。
pub fn read_target_text(
    target: &InputTarget,
    stderr: &mut dyn Write,
) -> Result<Option<String>, String> {
    let bytes = fs::read(&target.path)
        .map_err(|error| format!("读取输入文件 {} 失败：{error}", target.path.display()))?;

    if target.from_dir && looks_binary(&bytes) {
        let _ = writeln!(stderr, "跳过二进制文件：{}", target.path.display());
        return Ok(None);
    }

    match String::from_utf8(bytes) {
        Ok(text) => Ok(Some(text)),
        Err(_) if target.from_dir => {
            let _ = writeln!(stderr, "跳过非 UTF-8 文件：{}", target.path.display());
            Ok(None)
        }
        Err(error) => Err(format!(
            "读取输入文件 {} 失败（非有效 UTF-8）：{error}",
            target.path.display()
        )),
    }
}

fn temporary_path_for(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    target.with_file_name(format!(
        ".copypolish-{file_name}.tmp-{}-{timestamp}-{seq}",
        std::process::id()
    ))
}

#[cfg(unix)]
fn copy_permissions_if_exists(src: &Path, dst: &Path) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(src) {
        fs::set_permissions(dst, meta.permissions())
            .map_err(|error| format!("同步临时文件权限 {} 失败：{error}", dst.display()))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn copy_permissions_if_exists(_src: &Path, _dst: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
fn sync_directory(dir: &Path) -> Result<(), String> {
    let dir_to_open = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    fs::File::open(dir_to_open)
        .and_then(|file| file.sync_all())
        .map_err(|error| format!("同步目录 {} 失败：{error}", dir_to_open.display()))
}

#[cfg(not(unix))]
fn sync_directory(_dir: &Path) -> Result<(), String> {
    Ok(())
}

/// 原子写入目标文件（拒绝符号链接与 Windows reparse point）。
pub fn write_file_atomic(path: &Path, content: &str) -> Result<(), String> {
    reject_symlink_or_reparse(path, "目标文件")?;

    let tmp_path = temporary_path_for(path);
    reject_symlink_or_reparse(&tmp_path, "临时文件")?;

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .map_err(|error| {
            format!(
                "创建临时文件 {} 失败（目标：{}）：{error}",
                tmp_path.display(),
                path.display()
            )
        })?;

    if let Err(error) = file.write_all(content.as_bytes()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "写入临时文件 {} 失败（目标：{}）：{error}",
            tmp_path.display(),
            path.display()
        ));
    }

    if let Err(error) = file.sync_all() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "刷新临时文件 {} 失败（目标：{}）：{error}",
            tmp_path.display(),
            path.display()
        ));
    }
    drop(file);

    if let Err(error) = copy_permissions_if_exists(path, &tmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(error);
    }

    // 替换前再次校验目标路径，降低 TOCTOU 风险。
    if let Err(error) = reject_symlink_or_reparse(path, "目标文件") {
        let _ = fs::remove_file(&tmp_path);
        return Err(error);
    }

    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("原子替换目标文件 {} 失败：{error}", path.display()));
    }

    if let Some(parent) = path.parent() {
        sync_directory(parent)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "copypolish-batch-{tag}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn collect_targets_walks_allowed_extensions_and_skips_hidden_and_build_dirs() {
        let root = unique_temp_dir("walk");
        fs::write(root.join("a.md"), "在GitHub上").unwrap();
        fs::write(root.join("b.txt"), "花了5000元").unwrap();
        fs::write(root.join("ignore.rs"), "fn main() {}").unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join(".git").join("hidden.md"), "在GitHub上").unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::write(root.join("node_modules").join("dep.md"), "在GitHub上").unwrap();
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub").join("c.MD"), "在GitHub上").unwrap();

        let mut stderr = Vec::new();
        let filter = DirFilter::new(&[], &[], false).unwrap();
        let targets = collect_targets(
            std::slice::from_ref(&root),
            &[],
            &filter,
            false,
            &mut stderr,
        )
        .expect("collect should succeed");
        let names: Vec<String> = targets
            .iter()
            .map(|t| t.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.md", "b.txt", "c.MD"]);
        assert!(targets.iter().all(|t| t.from_dir));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn read_target_text_skips_binary_in_dir_and_errors_on_explicit_invalid_utf8() {
        let root = unique_temp_dir("binary");
        let bin_path = root.join("bin.txt");
        fs::write(&bin_path, [0x61, 0x00, 0xff, 0xfe]).unwrap();

        let mut stderr = Vec::new();
        let dir_target = InputTarget {
            path: bin_path.clone(),
            from_dir: true,
        };
        assert_eq!(read_target_text(&dir_target, &mut stderr), Ok(None));
        assert!(String::from_utf8_lossy(&stderr).contains("跳过二进制文件"));

        let explicit_target = InputTarget {
            path: bin_path,
            from_dir: false,
        };
        let err = read_target_text(&explicit_target, &mut stderr)
            .expect_err("explicit invalid UTF-8 must error");
        assert!(err.contains("非有效 UTF-8"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_file_atomic_replaces_content_without_leftover_temp_files() {
        let root = unique_temp_dir("atomic");
        let target = root.join("doc.md");
        fs::write(&target, "旧内容\r\n").unwrap();

        write_file_atomic(&target, "新内容\r\n").expect("atomic write should succeed");
        assert_eq!(fs::read_to_string(&target).unwrap(), "新内容\r\n");

        let remaining: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(remaining, vec!["doc.md"]);

        let _ = fs::remove_dir_all(&root);
    }
}
