// user_settings/model.rs
// =============================================================================
// 用户设置数据模型、配置常量、枚举类型与默认值定义。
// =============================================================================

use serde::{Deserialize, Serialize};

use super::desktop::{GlobalHotkeySettings, TraySettings};
use super::presets::UserPreset;
use crate::engine::{CharacterConversion, ReplacementPair};

/// 用户设置文件名（exe 同目录，YAML 格式）。
pub const SETTINGS_FILE_NAME: &str = "rules.yaml";
/// 设置备份文件名；主文件损坏时作为最后一次有效保存的恢复来源。
pub const SETTINGS_BACKUP_FILE_NAME: &str = "rules.yaml.bak";
/// 旧版设置文件名（JSON，仅用于一次性迁移读取）。
pub const LEGACY_SETTINGS_FILE_NAME: &str = "ccw-formatter-settings.json";
/// 设置文件解析前的最大字节数，避免异常文件导致无界内存分配。
pub const MAX_SETTINGS_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_SHORTCUT_BINDING_BYTES: usize = 128;

/// 主题模式：跟随系统 / 浅色 / 深色。
/// `#[serde(default)]` 确保旧版设置文件（无 theme 字段）可反序列化，
/// 默认回退为 `System`。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl std::fmt::Display for ThemeMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemeMode::System => write!(f, "system"),
            ThemeMode::Light => write!(f, "light"),
            ThemeMode::Dark => write!(f, "dark"),
        }
    }
}

/// 界面字体预设；实际字体栈由前端根据 key 应用，未安装字体自动回退。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FontFamily {
    #[default]
    System,
    MicrosoftYahei,
    Pingfang,
    NotoSansCjk,
    Simsun,
    Simhei,
}

/// 主界面编辑器字号预设。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum EditorFontSize {
    Small,
    #[default]
    Normal,
    Large,
    XLarge,
}

/// 主界面整体缩放预设。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UiScale {
    Compact,
    Small,
    #[default]
    Normal,
    Large,
    XLarge,
}

/// 输出更新模式：输入变化后实时排版，或由用户显式触发排版。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OutputMode {
    #[default]
    Realtime,
    Manual,
}

/// 主界面输入/输出布局。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutMode {
    #[default]
    Auto,
    Horizontal,
    Vertical,
}

/// 快捷键设置：总开关与各动作的绑定。
/// `#[serde(default)]` 确保旧版设置文件（无 shortcuts 字段）可反序列化，
/// 默认启用并使用内置默认组合键，行为与旧版本一致。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ShortcutSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_shortcut_bindings")]
    pub bindings: std::collections::BTreeMap<String, String>,
}

fn default_true() -> bool {
    true
}

/// 与前端 `frontend/src/lib/shortcuts.ts` 的 DEFAULT_SHORTCUT_BINDINGS 保持一致；
/// 组合键使用语义修饰键 CtrlOrCmd + KeyboardEvent.code 序列化。
pub fn default_shortcut_bindings() -> std::collections::BTreeMap<String, String> {
    std::collections::BTreeMap::from([
        ("format_now".to_string(), "CtrlOrCmd+Enter".to_string()),
        (
            "copy_output".to_string(),
            "CtrlOrCmd+Shift+KeyC".to_string(),
        ),
        ("open_settings".to_string(), "CtrlOrCmd+Comma".to_string()),
    ])
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            bindings: default_shortcut_bindings(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct UserSettings {
    #[serde(default)]
    pub enabled: Vec<String>,
    #[serde(default)]
    pub last_input: String,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub font: FontFamily,
    #[serde(default)]
    pub editor_font_size: EditorFontSize,
    #[serde(default)]
    pub ui_scale: UiScale,
    #[serde(default)]
    pub output_mode: OutputMode,
    #[serde(default)]
    pub layout_mode: LayoutMode,
    #[serde(default)]
    pub shortcuts: ShortcutSettings,
    /// 有序自定义字面量替换（请求层阶段，span 保护前执行）。
    #[serde(default)]
    pub replacements: Vec<ReplacementPair>,
    /// 简繁转换模式（互斥，默认 `None`）。
    #[serde(default)]
    pub conversion: CharacterConversion,
    /// 启动时是否恢复上次输入正文（隐私开关，默认关闭）。
    ///
    /// 关闭时：加载侧不得把 `last_input` 恢复到输入框；保存侧必须把
    /// `last_input` 清空后落盘，用户正文不进入 `rules.yaml`。
    /// `#[serde(default)]` 使旧版设置文件（无该字段）自动采用隐私默认。
    #[serde(default)]
    pub restore_last_input: bool,
    /// 用户自定义预设（可选，空时不写入 YAML 以保持向后兼容）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_presets: Vec<UserPreset>,
    /// 全局剪贴板排版热键（可选，默认关闭且默认态不写入 YAML）。
    #[serde(default, skip_serializing_if = "GlobalHotkeySettings::is_default")]
    pub global_hotkey: GlobalHotkeySettings,
    /// 系统托盘与关闭行为（可选，默认关闭且默认态不写入 YAML）。
    #[serde(default, skip_serializing_if = "TraySettings::is_default")]
    pub tray: TraySettings,
}

/// 设置加载提醒类型。
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SettingsLoadNotice {
    LegacySettingsDetected,
    LegacySettingsCorrupt,
    PrimarySettingsCorruptRecoveredFromBackup,
    PrimarySettingsCorruptNoUsableBackup,
    BackupSettingsCorrupt,
    /// exe 目录不可写，设置已回退保存到平台应用数据目录。
    UsingAppDataFallback,
    /// 部分自定义预设无效、冲突、重名或超出数量上限，已自动忽略。
    UserPresetsSanitized,
    /// 全局热键或托盘设置无效或存在依赖冲突，已自动重置为安全默认值。
    DesktopSettingsSanitized,
}

/// 设置加载结果及加载阶段产生的提醒。
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct LoadedUserSettings {
    pub settings: UserSettings,
    pub notices: Vec<SettingsLoadNotice>,
}
