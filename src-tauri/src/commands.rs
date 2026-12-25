// commands.rs
// =============================================================================
// Tauri command 层：前端唯一合法入口。
//
// 全部 command 由 engine / user_settings 提供。规则列表来自注册表，
// 保存/读取设置时通过 normalize_rule_keys 把旧版中文 key 迁移为稳定 key，
// 并安全丢弃未知规则。
// =============================================================================

use crate::engine::{self, CharacterConversion, ReplacementPair, RuleMeta};

/// Tauri IPC 对外错误分类。message 只包含用户可行动的安全提示，
/// 不直接透传用户正文、绝对路径或底层文件系统错误。
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommandErrorCode {
    InputTooLarge,
    TooManyRules,
    TooManyReplacements,
    ReplacementTooLarge,
    InvalidRegex,
    RegexTooComplex,
    TooManyRegexReplacements,
    InvalidPresetName,
    InvalidPresetImport,
    FileTooLarge,
    FileInvalidUtf8,
    FilePathUnsafe,
    FileIoFailed,
    SettingsTooLarge,
    SettingsInvalid,
    SettingsPermissionDenied,
    SettingsPathUnsafe,
    Internal,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct CommandError {
    pub code: CommandErrorCode,
    pub message: String,
}

impl CommandError {
    fn new(code: CommandErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub(crate) fn map_engine_error(error: String) -> CommandError {
    if error.contains("input text exceeds") {
        return CommandError::new(
            CommandErrorCode::InputTooLarge,
            "输入文本超过允许大小（10 MiB）。",
        );
    }
    if error.contains("rule selection exceeds") {
        return CommandError::new(
            CommandErrorCode::TooManyRules,
            "启用的规则数量超过允许上限。",
        );
    }
    if error.contains("regex replacements exceed") {
        return CommandError::new(
            CommandErrorCode::TooManyRegexReplacements,
            "正则替换项数量超过允许上限（32 条）。",
        );
    }
    if error.contains("replacements exceed") {
        return CommandError::new(
            CommandErrorCode::TooManyReplacements,
            "自定义替换项数量超过允许上限。",
        );
    }
    if error.contains("replacement fields exceed") {
        return CommandError::new(
            CommandErrorCode::ReplacementTooLarge,
            "自定义替换项字段超过允许大小。",
        );
    }
    if error.contains("exceeds the compiled size limit") {
        return CommandError::new(
            CommandErrorCode::RegexTooComplex,
            "正则替换过于复杂，超出允许的编译大小限制。",
        );
    }
    if error.contains("regex replacement pattern exceeds") {
        return CommandError::new(
            CommandErrorCode::InvalidRegex,
            "正则表达式长度超过允许上限（1 KiB）。",
        );
    }
    if error.contains("invalid regex replacement #")
        || error.contains("references a missing capture group")
    {
        let seq = error
            .split('#')
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .filter(|s| !s.is_empty());
        let message = match seq {
            Some(n) => format!("第 {n} 条正则替换无效，请检查语法与捕获组引用。"),
            None => "正则替换无效，请检查语法与捕获组引用。".to_string(),
        };
        return CommandError::new(CommandErrorCode::InvalidRegex, message);
    }
    CommandError::new(CommandErrorCode::Internal, "格式化失败，请检查输入后重试。")
}

fn map_settings_error(error: String) -> CommandError {
    if error.contains("exceeds the 2 MiB limit") {
        return CommandError::new(CommandErrorCode::SettingsTooLarge, "设置文件超过允许大小。");
    }
    if error.contains("symbolic link") || error.contains("reparse") {
        return CommandError::new(
            CommandErrorCode::SettingsPathUnsafe,
            "设置路径不安全，已拒绝写入。",
        );
    }
    if error.contains("permission")
        || error.contains("Permission")
        || error.contains("permission denied")
        || error.contains("Access is denied")
    {
        return CommandError::new(
            CommandErrorCode::SettingsPermissionDenied,
            "没有权限保存设置文件。",
        );
    }
    if error.contains("parse") || error.contains("invalid") || error.contains("corrupt") {
        return CommandError::new(
            CommandErrorCode::SettingsInvalid,
            "设置文件无效，已拒绝写入。",
        );
    }
    CommandError::new(CommandErrorCode::Internal, "设置保存失败，请稍后重试。")
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildCapabilities {
    pub simplified_trad_conversion: bool,
}

/// 返回当前 binary 编译时包含的可选能力。
#[tauri::command]
pub fn get_build_capabilities() -> BuildCapabilities {
    BuildCapabilities {
        simplified_trad_conversion: cfg!(feature = "simplified-trad-conversion"),
    }
}

#[cfg(test)]
mod tests {
    use super::{get_build_capabilities, map_engine_error, map_settings_error, CommandErrorCode};

    #[test]
    fn build_capabilities_match_the_compiled_feature() {
        assert_eq!(
            get_build_capabilities().simplified_trad_conversion,
            cfg!(feature = "simplified-trad-conversion"),
        );
    }

    #[test]
    fn command_errors_use_stable_codes_and_safe_messages() {
        let input =
            map_engine_error("input text exceeds the 10 MiB limit: secret body".to_string());
        assert_eq!(input.code, CommandErrorCode::InputTooLarge);
        assert!(!input.message.contains("secret body"));

        let settings = map_settings_error(
            "settings path must not be a symbolic link: /home/user/private/rules.yaml".to_string(),
        );
        assert_eq!(settings.code, CommandErrorCode::SettingsPathUnsafe);
        assert!(!settings.message.contains("/home/user"));

        let internal = map_engine_error("unexpected internal path /tmp/private/input".to_string());
        assert_eq!(internal.code, CommandErrorCode::Internal);
        assert!(!internal.message.contains("/tmp/private"));

        let regex_err =
            map_engine_error("invalid regex replacement #2: syntax (secret".to_string());
        assert_eq!(regex_err.code, CommandErrorCode::InvalidRegex);
        assert!(regex_err.message.contains("第 2 条"));
        assert!(!regex_err.message.contains("secret"));

        let complex =
            map_engine_error("regex replacement #1 exceeds the compiled size limit".to_string());
        assert_eq!(complex.code, CommandErrorCode::RegexTooComplex);

        let too_many = map_engine_error("regex replacements exceed the 32 item limit".to_string());
        assert_eq!(too_many.code, CommandErrorCode::TooManyRegexReplacements);
    }

    #[test]
    fn validate_commands_work_via_command_layer() {
        let issues = super::validate_replacements(vec![crate::engine::ReplacementPair {
            from: "(".to_string(),
            to: "".to_string(),
            active: true,
            is_regex: true,
        }]);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].code, "invalid_regex");

        let ok = super::validate_user_preset_name("  我的预设 ".to_string(), vec![]);
        assert_eq!(ok.unwrap(), "我的预设");
        let err =
            super::validate_user_preset_name("我的预设".to_string(), vec!["我的预设".to_string()])
                .unwrap_err();
        assert_eq!(err.code, CommandErrorCode::InvalidPresetName);
    }

    #[test]
    fn format_text_detailed_serializes_camel_case_dto() {
        let outcome = super::format_text_detailed(
            "在GitHub上".to_string(),
            crate::engine::RuleSelection::Defaults,
            None,
            None,
            Some(true),
        )
        .expect("format_text_detailed succeeds");
        let json = serde_json::to_value(&outcome).expect("serialize outcome");
        assert_eq!(json["text"], "在 GitHub 上");
        assert!(json.get("ruleHits").is_some());
        assert!(json.get("requestHits").is_some());
        assert!(json.get("totalChanges").is_some());
        assert!(json["diff"].is_array());
    }
}

/// format_text(text, selection, replacements, conversion) -> String / CommandError
///
/// `replacements` 与 `conversion` 为可选的请求层阶段；默认空 / None 时
/// 输出与扩展前完全一致，旧调用方可只传 `{ text, selection }`。
#[tauri::command]
pub fn format_text(
    text: String,
    selection: engine::RuleSelection,
    replacements: Option<Vec<ReplacementPair>>,
    conversion: Option<CharacterConversion>,
) -> Result<String, CommandError> {
    let req = engine::FormatRequest {
        text,
        selection,
        replacements: replacements.unwrap_or_default(),
        conversion: conversion.unwrap_or_default(),
    };
    engine::format_text(&req).map_err(map_engine_error)
}

/// format_text_detailed(text, selection, replacements, conversion, include_diff) -> FormatOutcome / CommandError
///
/// 返回排版文本、按规则命中统计与可选结构化 diff；保留 `format_text` 不变以兼容既有调用方。
#[tauri::command]
pub fn format_text_detailed(
    text: String,
    selection: engine::RuleSelection,
    replacements: Option<Vec<ReplacementPair>>,
    conversion: Option<CharacterConversion>,
    include_diff: Option<bool>,
) -> Result<engine::FormatOutcome, CommandError> {
    let req = engine::FormatRequest {
        text,
        selection,
        replacements: replacements.unwrap_or_default(),
        conversion: conversion.unwrap_or_default(),
    };
    let opts = engine::FormatOptions {
        include_diff: include_diff.unwrap_or(false),
    };
    engine::format_text_detailed(&req, &opts).map_err(map_engine_error)
}

/// get_user_settings() -> Option<LoadedUserSettings>
/// 读取 exe 同目录设置文件；不存在时返回 None（前端使用默认规则集）。
/// 历史中文规则 key 在读取时迁移为稳定 key。
#[tauri::command]
pub fn get_user_settings() -> Result<Option<crate::user_settings::LoadedUserSettings>, String> {
    Ok(crate::user_settings::load_with_status().map(|mut loaded| {
        loaded.settings.enabled = engine::normalize_rule_keys(&loaded.settings.enabled);
        loaded
    }))
}

/// get_settings_path() -> String / CommandError
/// 返回设置文件的完整路径（rules.yaml），供前端在设置弹窗中展示。
#[tauri::command]
pub fn get_settings_path() -> Result<String, CommandError> {
    Ok(crate::user_settings::settings_path()
        .to_string_lossy()
        .into_owned())
}

/// save_user_settings(settings)：写入 exe 同目录设置文件；失败时返回 CommandError。
/// 归一化规则 key：旧 key 迁移、未知 key 丢弃，避免无效数据被回写。
/// 写入成功后同步托盘与全局热键运行态。
#[tauri::command]
pub fn save_user_settings(
    app: tauri::AppHandle,
    settings: crate::user_settings::UserSettings,
) -> Result<(), CommandError> {
    let mut settings = settings;
    settings.enabled = engine::normalize_rule_keys(&settings.enabled);
    let _ = crate::user_settings::sanitize_user_settings(&mut settings);
    crate::user_settings::validate_user_settings(&settings).map_err(map_settings_error)?;
    crate::user_settings::save(&settings).map_err(map_settings_error)?;
    crate::desktop::sync_from_settings(&app, &settings);
    Ok(())
}

/// 返回桌面运行态只读快照（托盘/全局热键状态），不含敏感信息。
#[tauri::command]
pub fn get_desktop_runtime_status(app: tauri::AppHandle) -> crate::desktop::DesktopRuntimeStatus {
    use tauri::Manager;
    app.try_state::<crate::desktop::DesktopRuntimeState>()
        .map(|s| s.status_snapshot())
        .unwrap_or(crate::desktop::DesktopRuntimeStatus {
            tray_active: false,
            tray_error: None,
            hotkey_status: crate::desktop::HotkeyStatus::Disabled,
            hotkey_binding: None,
            hotkey_error: None,
        })
}

/// 显式执行一次剪贴板排版并返回安全结果 DTO。
#[tauri::command]
pub fn format_clipboard_now(app: tauri::AppHandle) -> crate::desktop::ClipboardFormatOutcome {
    crate::desktop::trigger_format_clipboard(&app)
}

/// 逐条校验自定义替换项（供 GUI 行内错误提示）。
#[tauri::command]
pub fn validate_replacements(replacements: Vec<ReplacementPair>) -> Vec<engine::ReplacementIssue> {
    engine::validate_replacements(&replacements)
}

/// 校验自定义预设名称（返回规范化后的名称或安全错误）。
#[tauri::command]
pub fn validate_user_preset_name(
    name: String,
    existing_names: Vec<String>,
) -> Result<String, CommandError> {
    crate::user_settings::validate_preset_name_with_existing(&name, &existing_names)
        .map_err(|msg| CommandError::new(CommandErrorCode::InvalidPresetName, msg))
}

fn map_preset_bundle_error(error: crate::user_settings::PresetBundleError) -> CommandError {
    use crate::user_settings::PresetBundleError;
    match error {
        PresetBundleError::TooLarge(msg) => CommandError::new(CommandErrorCode::InputTooLarge, msg),
        PresetBundleError::InvalidRegex(msg) => {
            CommandError::new(CommandErrorCode::InvalidRegex, msg)
        }
        PresetBundleError::InvalidJson(msg)
        | PresetBundleError::InvalidPreset(msg)
        | PresetBundleError::LimitExceeded(msg) => {
            CommandError::new(CommandErrorCode::InvalidPresetImport, msg)
        }
    }
}

/// 导出自定义预设为版本化 JSON（仅包含预设定义，绝不含正文或个人设置）。
#[tauri::command]
pub fn export_user_presets_json(
    presets: Vec<crate::user_settings::UserPreset>,
) -> Result<String, CommandError> {
    crate::user_settings::export_user_presets_json(&presets).map_err(map_preset_bundle_error)
}

/// 导入并校验自定义预设 JSON，与现有预设合并（重名跳过不覆盖）。
#[tauri::command]
pub fn import_user_presets_json(
    json: String,
    existing: Vec<crate::user_settings::UserPreset>,
) -> Result<crate::user_settings::PresetImportResult, CommandError> {
    crate::user_settings::import_user_presets_json(&json, &existing)
        .map_err(map_preset_bundle_error)
}

/// get_rules() -> Vec<RuleMeta>
/// 注册表内置规则元数据。
#[tauri::command]
pub fn get_rules() -> Result<Vec<RuleMeta>, String> {
    let rules = engine::default_rules();
    if rules.is_empty() {
        return Err("engine rule registry is empty".to_string());
    }
    Ok(rules)
}

/// get_enabled_defaults() -> Vec<String>
#[tauri::command]
pub fn get_enabled_defaults() -> Result<Vec<String>, String> {
    let defaults = engine::enabled_defaults();
    if defaults.is_empty() {
        return Err("engine default rules are empty".to_string());
    }
    Ok(defaults)
}

/// 返回内置工作流预设；预设只组合统一请求模型字段。
#[tauri::command]
pub fn get_presets() -> Result<Vec<engine::Preset>, String> {
    Ok(engine::presets())
}

pub(crate) fn map_file_io_error(error: crate::file_io::FileIoError) -> CommandError {
    use crate::file_io::FileIoError;
    match error {
        FileIoError::TooLarge => CommandError::new(
            CommandErrorCode::FileTooLarge,
            "文件超过允许大小（2 MiB）。",
        ),
        FileIoError::InvalidUtf8 => CommandError::new(
            CommandErrorCode::FileInvalidUtf8,
            "文件不是有效的 UTF-8 纯文本，已拒绝导入。",
        ),
        FileIoError::PathUnsafe => CommandError::new(
            CommandErrorCode::FilePathUnsafe,
            "目标路径不安全（符号链接或非普通文件），已拒绝读写。",
        ),
        FileIoError::IoFailed(_) => CommandError::new(
            CommandErrorCode::FileIoFailed,
            "文件读写失败，请检查权限或路径后重试。",
        ),
    }
}

/// 弹出原生打开对话框并由 Rust 后端安全读取 UTF-8 纯文本文件（最大 2 MiB）。
#[tauri::command]
pub async fn import_text_file(
    app: tauri::AppHandle,
) -> Result<crate::file_io::ImportTextFileResult, CommandError> {
    use tauri_plugin_dialog::DialogExt;

    tauri::async_runtime::spawn_blocking(move || {
        let picked = app
            .dialog()
            .file()
            .set_title("导入纯文本文件")
            .add_filter("纯文本与标记文档", crate::file_io::TEXT_FILE_EXTENSIONS)
            .blocking_pick_file();

        let Some(file_path) = picked else {
            return Ok(crate::file_io::ImportTextFileResult::cancelled());
        };
        let path = file_path
            .into_path()
            .map_err(|_| map_file_io_error(crate::file_io::FileIoError::PathUnsafe))?;
        let (content, file_name) =
            crate::file_io::read_text_file(&path).map_err(map_file_io_error)?;
        Ok(crate::file_io::ImportTextFileResult {
            cancelled: false,
            content: Some(content),
            file_name,
        })
    })
    .await
    .map_err(|_| CommandError::new(CommandErrorCode::FileIoFailed, "文件导入任务异常中断。"))?
}

/// 弹出原生保存对话框并由 Rust 后端原子写入 UTF-8 纯文本文件（最大 2 MiB）。
#[tauri::command]
pub async fn export_text_file(
    app: tauri::AppHandle,
    content: String,
) -> Result<crate::file_io::ExportTextFileResult, CommandError> {
    use tauri_plugin_dialog::DialogExt;

    if content.len() as u64 > crate::file_io::MAX_TEXT_FILE_BYTES {
        return Err(map_file_io_error(crate::file_io::FileIoError::TooLarge));
    }

    tauri::async_runtime::spawn_blocking(move || {
        let picked = app
            .dialog()
            .file()
            .set_title("导出排版结果")
            .set_file_name("formatted.md")
            .add_filter("纯文本与标记文档", crate::file_io::TEXT_FILE_EXTENSIONS)
            .blocking_save_file();

        let Some(file_path) = picked else {
            return Ok(crate::file_io::ExportTextFileResult::cancelled());
        };
        let path = file_path
            .into_path()
            .map_err(|_| map_file_io_error(crate::file_io::FileIoError::PathUnsafe))?;
        let file_name =
            crate::file_io::write_text_file_atomic(&path, &content).map_err(map_file_io_error)?;
        Ok(crate::file_io::ExportTextFileResult {
            cancelled: false,
            file_name,
        })
    })
    .await
    .map_err(|_| CommandError::new(CommandErrorCode::FileIoFailed, "文件导出任务异常中断。"))?
}
