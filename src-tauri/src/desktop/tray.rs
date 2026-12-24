//! 系统托盘生命周期管理（复用 `app.default_window_icon()`，无额外图片资产）。

use std::collections::BTreeSet;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

use super::DesktopRuntimeState;
use crate::engine::{self, CharacterConversion, RuleSelection};
use crate::user_settings::{self, UserSettings};

pub const TRAY_ID: &str = "copypolish-tray";
const MENU_TOGGLE_WINDOW: &str = "tray_toggle_window";
const MENU_FORMAT_CLIPBOARD: &str = "tray_format_clipboard";
const MENU_PRESETS_SUBMENU: &str = "tray_presets_submenu";
const MENU_PRESET_BUILTIN_PREFIX: &str = "tray_preset:builtin:";
const MENU_PRESET_USER_PREFIX: &str = "tray_preset:user:";
const MENU_QUIT: &str = "tray_quit";
const DEFAULT_TOOLTIP: &str = "文案净排 CopyPolish";

fn effective_conversion(conversion: CharacterConversion) -> CharacterConversion {
    if cfg!(feature = "simplified-trad-conversion") {
        conversion
    } else {
        CharacterConversion::None
    }
}

fn resolve_selection_keys(selection: &RuleSelection) -> Vec<String> {
    match selection {
        RuleSelection::All => engine::default_rules()
            .into_iter()
            .map(|rule| rule.key)
            .collect(),
        RuleSelection::Defaults => engine::enabled_defaults(),
        RuleSelection::Only { keys } => engine::normalize_rule_keys(keys),
        RuleSelection::None => Vec::new(),
    }
}

/// 判断当前设置是否精确匹配某个内置或自定义预设，并返回对应的托盘菜单项 ID。
/// 规则 key 集合按无序集合比对；若未精确匹配任何预设，返回 `None`（自定义态）。
pub(crate) fn active_preset_menu_id(settings: &UserSettings) -> Option<String> {
    let current_keys: BTreeSet<String> = engine::normalize_rule_keys(&settings.enabled)
        .into_iter()
        .collect();
    let current_conversion = effective_conversion(settings.conversion);

    for preset in engine::presets() {
        let preset_keys: BTreeSet<String> = resolve_selection_keys(&preset.selection)
            .into_iter()
            .collect();
        if current_keys == preset_keys
            && settings.replacements == preset.replacements
            && current_conversion == effective_conversion(preset.conversion)
        {
            return Some(format!("{MENU_PRESET_BUILTIN_PREFIX}{}", preset.key));
        }
    }

    for user_preset in &settings.user_presets {
        let preset_keys: BTreeSet<String> = engine::normalize_rule_keys(&user_preset.enabled)
            .into_iter()
            .collect();
        if current_keys == preset_keys
            && settings.replacements == user_preset.replacements
            && current_conversion == effective_conversion(user_preset.conversion)
        {
            return Some(format!("{MENU_PRESET_USER_PREFIX}{}", user_preset.name));
        }
    }

    None
}

/// 根据托盘预设菜单项 ID 应用对应预设，返回更新后的 `UserSettings` 与预设显示名。
/// 仅更新 `enabled` / `replacements` / `conversion` 并执行隐私归一化，保留其他配置字段不变。
pub(crate) fn apply_preset_by_menu_id(
    settings: &UserSettings,
    menu_id: &str,
) -> Option<(UserSettings, String)> {
    if let Some(key) = menu_id.strip_prefix(MENU_PRESET_BUILTIN_PREFIX) {
        let preset = engine::presets().into_iter().find(|item| item.key == key)?;
        let mut next = settings.clone();
        next.enabled = resolve_selection_keys(&preset.selection);
        next.replacements = preset.replacements;
        next.conversion = effective_conversion(preset.conversion);
        user_settings::enforce_input_privacy(&mut next);
        return Some((next, preset.name));
    }

    if let Some(name) = menu_id.strip_prefix(MENU_PRESET_USER_PREFIX) {
        let user_preset = settings
            .user_presets
            .iter()
            .find(|item| item.name == name)?;
        let mut next = settings.clone();
        next.enabled = engine::normalize_rule_keys(&user_preset.enabled);
        next.replacements = user_preset.replacements.clone();
        next.conversion = effective_conversion(user_preset.conversion);
        user_settings::enforce_input_privacy(&mut next);
        return Some((next, user_preset.name.clone()));
    }

    None
}

fn is_preset_menu_id(menu_id: &str) -> bool {
    menu_id.starts_with(MENU_PRESET_BUILTIN_PREFIX) || menu_id.starts_with(MENU_PRESET_USER_PREFIX)
}

fn build_tray_menu(app: &AppHandle, settings: &UserSettings) -> tauri::Result<Menu<tauri::Wry>> {
    let toggle = MenuItem::with_id(
        app,
        MENU_TOGGLE_WINDOW,
        "显示 / 隐藏主窗口",
        true,
        None::<&str>,
    )?;
    let format_now = MenuItem::with_id(
        app,
        MENU_FORMAT_CLIPBOARD,
        "立即排版剪贴板",
        true,
        None::<&str>,
    )?;

    let active_id = active_preset_menu_id(settings);
    let mut presets_builder = SubmenuBuilder::with_id(app, MENU_PRESETS_SUBMENU, "排版预设");
    for preset in engine::presets() {
        let id = format!("{MENU_PRESET_BUILTIN_PREFIX}{}", preset.key);
        let checked = active_id.as_deref() == Some(id.as_str());
        let item = CheckMenuItem::with_id(app, id, &preset.name, true, checked, None::<&str>)?;
        presets_builder = presets_builder.item(&item);
    }
    if !settings.user_presets.is_empty() {
        presets_builder = presets_builder.separator();
        for user_preset in &settings.user_presets {
            let id = format!("{MENU_PRESET_USER_PREFIX}{}", user_preset.name);
            let checked = active_id.as_deref() == Some(id.as_str());
            let item =
                CheckMenuItem::with_id(app, id, &user_preset.name, true, checked, None::<&str>)?;
            presets_builder = presets_builder.item(&item);
        }
    }
    let presets_submenu = presets_builder.build()?;

    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "退出文案净排", true, None::<&str>)?;

    Menu::with_items(app, &[&toggle, &format_now, &presets_submenu, &sep, &quit])
}

/// 根据设置动态创建、刷新或销毁系统托盘图标；失败时降级记录错误，绝不 panic。
pub fn sync_tray(app: &AppHandle, state: &DesktopRuntimeState, settings: &UserSettings) {
    if !settings.tray.enabled {
        remove_tray_quietly(app);
        state.set_tray_status(false, None);
        return;
    }

    let menu = match build_tray_menu(app, settings) {
        Ok(m) => m,
        Err(_) => {
            let active = app.tray_by_id(TRAY_ID).is_some();
            state.set_tray_status(active, Some("创建托盘菜单失败。".to_string()));
            return;
        }
    };

    if let Some(existing) = app.tray_by_id(TRAY_ID) {
        match existing.set_menu(Some(menu)) {
            Ok(_) => state.set_tray_status(true, None),
            Err(_) => state.set_tray_status(true, Some("刷新托盘菜单失败。".to_string())),
        }
        return;
    }

    let Some(icon) = app.default_window_icon().cloned() else {
        state.set_tray_status(
            false,
            Some("未找到应用默认图标，无法创建系统托盘。".to_string()),
        );
        return;
    };

    let built = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(DEFAULT_TOOLTIP)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|handle, event| {
            let id = event.id.as_ref();
            match id {
                MENU_TOGGLE_WINDOW => super::toggle_main_window(handle),
                MENU_FORMAT_CLIPBOARD => {
                    let app_handle = handle.clone();
                    std::thread::spawn(move || {
                        super::trigger_format_clipboard(&app_handle);
                    });
                }
                MENU_QUIT => super::quit_application(handle),
                _ if is_preset_menu_id(id) => super::apply_preset_from_tray(handle, id),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                super::show_main_window(tray.app_handle());
            }
        })
        .build(app);

    match built {
        Ok(_) => state.set_tray_status(true, None),
        Err(_) => {
            state.set_tray_status(false, Some("系统托盘初始化失败，已自动降级。".to_string()))
        }
    }
}

/// 更新托盘图标 Tooltip（仅在托盘已创建时生效）。
pub fn update_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

/// 安静销毁托盘图标，避免退出时留下幽灵图标。
pub fn remove_tray_quietly(app: &AppHandle) {
    let _ = app.remove_tray_by_id(TRAY_ID);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{presets as builtin_presets, ReplacementPair};
    use crate::user_settings::{ThemeMode, UserPreset};

    #[test]
    fn active_preset_matches_builtin_preset_order_insensitively() {
        let mut settings = UserSettings::default();
        let mut defaults = engine::enabled_defaults();
        defaults.reverse();
        settings.enabled = defaults;
        assert_eq!(
            active_preset_menu_id(&settings).as_deref(),
            Some("tray_preset:builtin:copywriting")
        );

        // 添加一条替换项后不再精确匹配内置预设，进入自定义态
        settings.replacements.push(ReplacementPair {
            from: "foo".to_string(),
            to: "bar".to_string(),
            active: true,
            is_regex: false,
        });
        assert_eq!(active_preset_menu_id(&settings), None);
    }

    #[test]
    fn active_preset_matches_user_preset_and_applies_cleanly() {
        let mut settings = UserSettings {
            enabled: engine::enabled_defaults(),
            theme: ThemeMode::Dark,
            last_input: "不应保留的正文".to_string(),
            restore_last_input: false,
            user_presets: vec![UserPreset {
                name: "公文校对".to_string(),
                enabled: vec!["spacing.cjk-latin".to_string()],
                replacements: vec![ReplacementPair {
                    from: "登录".to_string(),
                    to: "登入".to_string(),
                    active: true,
                    is_regex: false,
                }],
                conversion: CharacterConversion::None,
            }],
            ..UserSettings::default()
        };

        // 应用自定义预设
        let (next, display_name) = apply_preset_by_menu_id(&settings, "tray_preset:user:公文校对")
            .expect("user preset should resolve");
        assert_eq!(display_name, "公文校对");
        assert_eq!(next.enabled, vec!["spacing.cjk-latin".to_string()]);
        assert_eq!(next.replacements.len(), 1);
        assert_eq!(next.theme, ThemeMode::Dark);
        assert!(next.last_input.is_empty());
        assert_eq!(
            active_preset_menu_id(&next).as_deref(),
            Some("tray_preset:user:公文校对")
        );

        // 应用内置预设（PDF 清洗）
        settings.restore_last_input = true;
        let (pdf_next, pdf_name) =
            apply_preset_by_menu_id(&settings, "tray_preset:builtin:pdf-cleaning")
                .expect("builtin preset should resolve");
        let pdf_preset = builtin_presets()
            .into_iter()
            .find(|p| p.key == "pdf-cleaning")
            .unwrap();
        assert_eq!(pdf_name, pdf_preset.name);
        assert_eq!(pdf_next.last_input, "不应保留的正文");
        assert_eq!(
            active_preset_menu_id(&pdf_next).as_deref(),
            Some("tray_preset:builtin:pdf-cleaning")
        );

        // 未知菜单 ID 返回 None
        assert!(apply_preset_by_menu_id(&settings, "tray_preset:builtin:missing").is_none());
        assert!(apply_preset_by_menu_id(&settings, "tray_preset:user:missing").is_none());
    }
}
