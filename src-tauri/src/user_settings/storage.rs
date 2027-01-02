// user_settings/storage.rs
// =============================================================================
// 设置存储路径决策、符号链接 / 重解析点安全防护与原子文件读写。
// =============================================================================

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use super::model::{
    LoadedUserSettings, SettingsLoadNotice, UserSettings, LEGACY_SETTINGS_FILE_NAME,
    MAX_SETTINGS_FILE_BYTES, SETTINGS_BACKUP_FILE_NAME, SETTINGS_FILE_NAME,
};
use super::validation::{sanitize_user_settings, validate_user_settings};

static TEMPORARY_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);
static SETTINGS_SAVE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

/// 由设置文件路径派生备份路径：在文件名后追加 `.bak`。
/// 生产设置文件固定为 `rules.yaml`，派生结果即 `rules.yaml.bak`；
/// 测试使用随机临时文件名时各自得到唯一备份路径，避免并行测试共享
/// 同一备份文件产生竞态。
pub(crate) fn backup_path_for(settings_path: &Path) -> PathBuf {
    let mut name = settings_path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".bak");
    settings_path.with_file_name(name)
}

/// 为设置保存生成进程/时间唯一的临时路径，避免多个进程共享固定
/// `rules.yaml.tmp` 时互相覆盖或误操作未知文件。
pub(super) fn temporary_path_for(settings_path: &Path) -> PathBuf {
    let file_name = settings_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("rules.yaml");
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let counter = TEMPORARY_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    settings_path.with_file_name(format!(
        ".{file_name}.tmp-{}-{timestamp}-{counter}",
        std::process::id()
    ))
}

/// 不跟随链接检查设置写入目标。设置路径、备份路径和临时路径都必须
/// 是普通文件或尚不存在；否则拒绝操作，避免把内容写到非预期目标。
fn reject_symlink(path: &Path, label: &str) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "{label} path must not be a symbolic link: {}",
            path.display()
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "inspect {label} path {} failed: {error}",
            path.display()
        )),
    }
}

#[cfg(unix)]
fn set_private_permissions(file: &fs::File, path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|error| {
            format!(
                "set private permissions on {} failed: {error}",
                path.display()
            )
        })
}

#[cfg(not(unix))]
fn set_private_permissions(_file: &fs::File, _path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
fn sync_directory(dir: &Path) -> Result<(), String> {
    fs::File::open(dir)
        .and_then(|file| file.sync_all())
        .map_err(|error| format!("sync settings directory {} failed: {error}", dir.display()))
}

#[cfg(not(unix))]
fn sync_directory(_dir: &Path) -> Result<(), String> {
    Ok(())
}

/// 设置保存目录决策（ADR：docs/decisions/settings-storage-policy.md，方案 B）：
/// 1. E2E 注入目录优先（仅 e2e feature）；
/// 2. exe 同目录已存在任何设置文件（rules.yaml / .bak / 旧 JSON）→ 继续使用；
/// 3. exe 同目录可写 → 继续使用（现有便携用户行为不变）；
/// 4. exe 目录不可写 → 回退平台应用数据目录（Windows `%APPDATA%\CopyPolish`、
///    Linux/macOS `$XDG_CONFIG_HOME/CopyPolish` 或 `~/.config/CopyPolish`），
///    并标记 fallback 以便 UI 提示；
/// 5. 均不可用 → 维持 exe 目录，让保存错误按原诊断信息呈现。
///
/// 决策在进程内只做一次（OnceLock 缓存），不在保存时改变位置。
struct StorageDecision {
    dir: PathBuf,
    uses_app_data_fallback: bool,
}

static STORAGE: OnceLock<StorageDecision> = OnceLock::new();

/// 平台应用数据目录（不保证存在）。
fn app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("CopyPolish"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("CopyPolish"))
    }
}

/// 目录中是否已存在任何形式的设置文件。
pub(super) fn dir_has_any_settings(dir: &Path) -> bool {
    dir.join(SETTINGS_FILE_NAME).exists()
        || dir.join(SETTINGS_BACKUP_FILE_NAME).exists()
        || dir.join(LEGACY_SETTINGS_FILE_NAME).exists()
}

/// 通过创建临时探针文件判断目录可写性；探针随后立即删除。
pub(crate) fn dir_is_writable(dir: &Path) -> bool {
    // GitLab Linux Runner 可能以 root 运行；root 可以绕过 Unix 的目录
    // 写保护并成功创建文件。先检查权限位，保持“明确标记为只读的目录”
    // 的语义，再用探针覆盖 ACL、挂载和其它实际文件系统限制。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let Ok(metadata) = fs::metadata(dir) else {
            return false;
        };
        if metadata.permissions().mode() & 0o222 == 0 {
            return false;
        }
    }

    let probe = dir.join(format!(".copypolish-write-probe-{}", std::process::id()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// 纯决策函数：返回 (生效目录, 是否回退到应用数据目录)。供单元测试注入。
pub(super) fn resolve_storage_dir(
    exe_dir: Option<&Path>,
    app_dir: Option<&Path>,
) -> (PathBuf, bool) {
    if let Some(exe) = exe_dir {
        if dir_has_any_settings(exe) {
            return (exe.to_path_buf(), false);
        }
        if dir_is_writable(exe) {
            return (exe.to_path_buf(), false);
        }
    }
    if let Some(app) = app_dir {
        if fs::create_dir_all(app).is_ok() && dir_is_writable(app) {
            return (app.to_path_buf(), true);
        }
    }
    (
        exe_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
        false,
    )
}

fn storage() -> &'static StorageDecision {
    STORAGE.get_or_init(|| {
        #[cfg(any(feature = "e2e-wdio", feature = "e2e-webdriver"))]
        if let Ok(dir) = std::env::var("COPYPOLISH_E2E_SETTINGS_DIR") {
            if !dir.is_empty() {
                return StorageDecision {
                    dir: PathBuf::from(dir),
                    uses_app_data_fallback: false,
                };
            }
        }

        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        let (dir, fallback) = resolve_storage_dir(exe_dir.as_deref(), app_data_dir().as_deref());
        StorageDecision {
            dir,
            uses_app_data_fallback: fallback,
        }
    })
}

/// 设置文件所在目录（进程内决策一次）。
pub fn settings_dir() -> PathBuf {
    storage().dir.clone()
}

pub fn settings_path() -> PathBuf {
    storage().dir.join(SETTINGS_FILE_NAME)
}

/// 当前是否因 exe 目录不可写而回退到平台应用数据目录。
pub fn uses_app_data_fallback() -> bool {
    storage().uses_app_data_fallback
}

#[cfg(windows)]
fn is_symlink_or_reparse(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    metadata.file_type().is_symlink()
        || (metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
fn is_symlink_or_reparse(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

/// 严格从指定路径加载项目级 `rules.yaml`（供 CLI `--config <路径>` 使用）。
/// 拒绝符号链接/Windows reparse point、非普通文件、超过 2 MiB、非 UTF-8、非法 YAML 或超出硬资源上限，
/// 任何错误都直接返回 `Err`，绝不静默回退默认值。
pub fn load_strict_from_path(path: &Path) -> Result<LoadedUserSettings, String> {
    use std::io::Read;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let parent_meta = fs::symlink_metadata(parent).map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                format!("配置文件目录不存在：{}", parent.display())
            } else {
                format!("检查配置文件目录 {} 失败：{error}", parent.display())
            }
        })?;
        if is_symlink_or_reparse(&parent_meta) || !parent_meta.is_dir() {
            return Err(format!(
                "安全策略拒绝从符号链接或非目录路径读取配置：{}",
                parent.display()
            ));
        }
    }

    let metadata = fs::symlink_metadata(path).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            format!("读取配置文件 {} 失败：文件不存在", path.display())
        } else {
            format!("读取配置文件 {} 失败：{error}", path.display())
        }
    })?;
    if is_symlink_or_reparse(&metadata) {
        return Err(format!(
            "安全策略拒绝读取符号链接或重解析点配置文件：{}",
            path.display()
        ));
    }
    if !metadata.is_file() {
        return Err(format!("配置文件路径不是普通文件：{}", path.display()));
    }
    if metadata.len() > MAX_SETTINGS_FILE_BYTES {
        return Err(format!(
            "配置文件超过 {} MiB 上限：{}",
            MAX_SETTINGS_FILE_BYTES / (1024 * 1024),
            path.display()
        ));
    }

    let file = fs::File::open(path)
        .map_err(|error| format!("打开配置文件 {} 失败：{error}", path.display()))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_SETTINGS_FILE_BYTES) as usize);
    file.take(MAX_SETTINGS_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("读取配置文件 {} 失败：{error}", path.display()))?;
    if bytes.len() as u64 > MAX_SETTINGS_FILE_BYTES {
        return Err(format!(
            "配置文件超过 {} MiB 上限：{}",
            MAX_SETTINGS_FILE_BYTES / (1024 * 1024),
            path.display()
        ));
    }

    let text = String::from_utf8(bytes)
        .map_err(|_| format!("配置文件 {} 不是有效的 UTF-8 文本", path.display()))?;
    let mut settings: UserSettings = serde_yaml::from_str(&text).map_err(|error| {
        format!(
            "解析配置文件 {} 失败（YAML 格式错误）：{error}",
            path.display()
        )
    })?;
    validate_user_settings(&settings)
        .map_err(|error| format!("配置文件 {} 校验失败：{error}", path.display()))?;
    let notices = sanitize_user_settings(&mut settings);
    Ok(LoadedUserSettings { settings, notices })
}

/// 从指定路径读取 YAML 设置，并返回加载过程中的软归一化提示。
/// 文件缺失、超过 2 MiB、YAML 解析失败或超出硬资源上限时返回 None。
pub fn load_from_with_notices(path: &Path) -> Option<(UserSettings, Vec<SettingsLoadNotice>)> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_SETTINGS_FILE_BYTES {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let mut settings: UserSettings = serde_yaml::from_str(&text).ok()?;
    validate_user_settings(&settings).ok()?;
    let notices = sanitize_user_settings(&mut settings);
    Some((settings, notices))
}

/// 从指定路径读取 YAML 设置；文件缺失或解析失败时返回 None（调用方自行回落默认值）。
///
/// 仅执行 YAML 解析与硬资源上限校验（不静默清空 `last_input`，供隐私单测独立验证）。
pub fn load_from(path: &Path) -> Option<UserSettings> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_SETTINGS_FILE_BYTES {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let settings = serde_yaml::from_str(&text).ok()?;
    validate_user_settings(&settings).ok()?;
    Some(settings)
}

pub fn save_to(path: &Path, settings: &UserSettings) -> Result<(), String> {
    let _save_guard = SETTINGS_SAVE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .map_err(|_| "settings save lock is poisoned".to_string())?;
    validate_user_settings(settings)?;
    let yaml = serde_yaml::to_string(settings)
        .map_err(|e| format!("serialize settings for {}: {e}", path.display()))?;
    if yaml.len() as u64 > MAX_SETTINGS_FILE_BYTES {
        return Err(format!(
            "settings exceed the {} MiB limit",
            MAX_SETTINGS_FILE_BYTES / (1024 * 1024)
        ));
    }
    let dir = path
        .parent()
        .ok_or_else(|| format!("settings path has no parent directory: {}", path.display()))?;

    if !dir.exists() {
        return Err(format!(
            "settings directory does not exist: {}; target settings file is {}",
            dir.display(),
            path.display()
        ));
    }
    if !dir.is_dir() {
        return Err(format!(
            "settings parent path is not a directory: {}",
            dir.display()
        ));
    }

    reject_symlink(path, "settings")?;
    let backup_path = backup_path_for(path);
    reject_symlink(&backup_path, "settings backup")?;
    let tmp_path = temporary_path_for(path);
    reject_symlink(&tmp_path, "temporary settings")?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .map_err(|error| {
            format!(
                "create temporary settings file {} failed; target settings file is {}; directory is {}; error: {error}",
                tmp_path.display(),
                path.display(),
                dir.display()
            )
        })?;
    if let Err(error) = set_private_permissions(&file, &tmp_path) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(error);
    }
    if let Err(error) = file.write_all(yaml.as_bytes()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "write temporary settings file {} failed; target settings file is {}: {error}",
            tmp_path.display(),
            path.display()
        ));
    }
    if let Err(error) = file.sync_all() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "flush temporary settings file {} failed; target settings file is {}: {error}",
            tmp_path.display(),
            path.display()
        ));
    }
    drop(file);

    // 先保留当前有效文件，再替换主文件。若备份轮换失败，主文件仍保持不变。
    let mut backup_moved = false;
    if path.exists() {
        if backup_path.exists() {
            reject_symlink(&backup_path, "settings backup")?;
            fs::remove_file(&backup_path).map_err(|e| {
                format!(
                    "remove previous settings backup {} failed; target settings file is {}: {e}",
                    backup_path.display(),
                    path.display()
                )
            })?;
        }
        fs::rename(path, &backup_path).map_err(|e| {
            format!(
                "backup settings file {} to {} failed: {e}",
                path.display(),
                backup_path.display()
            )
        })?;
        if let Err(error) = set_private_permissions(
            &fs::File::open(&backup_path).map_err(|e| {
                format!("open settings backup {} failed: {e}", backup_path.display())
            })?,
            &backup_path,
        ) {
            let _ = fs::rename(&backup_path, path);
            let _ = fs::remove_file(&tmp_path);
            return Err(error);
        }
        backup_moved = true;
        sync_directory(dir)?;
    }

    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        if backup_moved && !path.exists() {
            let _ = fs::rename(&backup_path, path);
        }
        return Err(format!(
            "replace settings file {} with temporary file {} failed; directory is {}: {error}",
            path.display(),
            tmp_path.display(),
            dir.display()
        ));
    }
    sync_directory(dir)?;
    Ok(())
}

/// 读取指定目录下的设置，并在主文件损坏时尝试使用备份。
pub fn load_from_dir_with_status(dir: &Path) -> Option<LoadedUserSettings> {
    let path = dir.join(SETTINGS_FILE_NAME);
    let backup_path = dir.join(SETTINGS_BACKUP_FILE_NAME);
    let legacy = dir.join(LEGACY_SETTINGS_FILE_NAME);
    let primary_exists = path.exists();
    let backup_exists = backup_path.exists();

    if let Some((settings, mut notices)) = load_from_with_notices(&path) {
        if backup_exists && load_from(&backup_path).is_none() {
            notices.push(SettingsLoadNotice::BackupSettingsCorrupt);
        }
        return Some(LoadedUserSettings { settings, notices });
    }

    if let Some((settings, mut notices)) = load_from_with_notices(&backup_path) {
        notices.insert(
            0,
            SettingsLoadNotice::PrimarySettingsCorruptRecoveredFromBackup,
        );
        return Some(LoadedUserSettings { settings, notices });
    }

    if legacy.exists() {
        if let Ok(json) = fs::read_to_string(&legacy) {
            if let Ok(settings) = serde_json::from_str::<UserSettings>(&json) {
                // 迁移成功与否不影响本次返回；失败则下次再试。
                let _ = save_to(&path, &settings);
                return Some(LoadedUserSettings {
                    settings,
                    notices: vec![SettingsLoadNotice::LegacySettingsDetected],
                });
            }
        }
        return Some(LoadedUserSettings {
            settings: UserSettings::default(),
            notices: vec![SettingsLoadNotice::LegacySettingsCorrupt],
        });
    }

    if primary_exists || backup_exists {
        let mut notices = vec![SettingsLoadNotice::PrimarySettingsCorruptNoUsableBackup];
        if backup_exists {
            notices.push(SettingsLoadNotice::BackupSettingsCorrupt);
        }
        return Some(LoadedUserSettings {
            settings: UserSettings::default(),
            notices,
        });
    }
    None
}

/// 读取指定目录下的用户设置（含旧版 JSON 迁移逻辑），供测试注入目录。
#[cfg(test)]
pub fn load_from_dir(dir: &Path) -> Option<UserSettings> {
    load_from_dir_with_status(dir).map(|loaded| loaded.settings)
}

pub fn load_with_status() -> Option<LoadedUserSettings> {
    let mut loaded = load_from_dir_with_status(&settings_dir())?;
    if uses_app_data_fallback() {
        loaded
            .notices
            .push(SettingsLoadNotice::UsingAppDataFallback);
    }
    Some(loaded)
}

pub fn save(settings: &UserSettings) -> Result<(), String> {
    save_to(&settings_path(), settings)
}
