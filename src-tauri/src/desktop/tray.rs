//! 系统托盘生命周期管理（复用 `app.default_window_icon()`，无额外图片资产）。

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

use super::DesktopRuntimeState;
use crate::user_settings::TraySettings;

pub const TRAY_ID: &str = "copypolish-tray";
const MENU_TOGGLE_WINDOW: &str = "tray_toggle_window";
const MENU_FORMAT_CLIPBOARD: &str = "tray_format_clipboard";
const MENU_QUIT: &str = "tray_quit";
const DEFAULT_TOOLTIP: &str = "文案净排 CopyPolish";

/// 根据设置动态创建或销毁系统托盘图标；失败时降级记录错误，绝不 panic。
pub fn sync_tray(app: &AppHandle, state: &DesktopRuntimeState, cfg: &TraySettings) {
    if !cfg.enabled {
        remove_tray_quietly(app);
        state.set_tray_status(false, None);
        return;
    }

    if app.tray_by_id(TRAY_ID).is_some() {
        state.set_tray_status(true, None);
        return;
    }

    let Some(icon) = app.default_window_icon().cloned() else {
        state.set_tray_status(
            false,
            Some("未找到应用默认图标，无法创建系统托盘。".to_string()),
        );
        return;
    };

    let toggle = match MenuItem::with_id(
        app,
        MENU_TOGGLE_WINDOW,
        "显示 / 隐藏主窗口",
        true,
        None::<&str>,
    ) {
        Ok(item) => item,
        Err(_) => {
            state.set_tray_status(false, Some("创建托盘菜单失败。".to_string()));
            return;
        }
    };
    let format_now = match MenuItem::with_id(
        app,
        MENU_FORMAT_CLIPBOARD,
        "立即排版剪贴板",
        true,
        None::<&str>,
    ) {
        Ok(item) => item,
        Err(_) => {
            state.set_tray_status(false, Some("创建托盘菜单失败。".to_string()));
            return;
        }
    };
    let sep = match PredefinedMenuItem::separator(app) {
        Ok(item) => item,
        Err(_) => {
            state.set_tray_status(false, Some("创建托盘菜单失败。".to_string()));
            return;
        }
    };
    let quit = match MenuItem::with_id(app, MENU_QUIT, "退出文案净排", true, None::<&str>) {
        Ok(item) => item,
        Err(_) => {
            state.set_tray_status(false, Some("创建托盘菜单失败。".to_string()));
            return;
        }
    };

    let menu = match Menu::with_items(app, &[&toggle, &format_now, &sep, &quit]) {
        Ok(m) => m,
        Err(_) => {
            state.set_tray_status(false, Some("创建托盘菜单失败。".to_string()));
            return;
        }
    };

    let built = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(DEFAULT_TOOLTIP)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|handle, event| match event.id.as_ref() {
            MENU_TOGGLE_WINDOW => super::toggle_main_window(handle),
            MENU_FORMAT_CLIPBOARD => {
                let app_handle = handle.clone();
                std::thread::spawn(move || {
                    super::trigger_format_clipboard(&app_handle);
                });
            }
            MENU_QUIT => super::quit_application(handle),
            _ => {}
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
