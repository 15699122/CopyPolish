//! 显式全局热键解析、注册/注销与 Linux Wayland / 冲突优雅降级。

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use super::DesktopRuntimeState;
use crate::user_settings::{validate_global_hotkey_binding, GlobalHotkeySettings};

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyStatus {
    Disabled,
    Active,
    Failed,
    Unsupported,
}

fn code_from_str(code: &str) -> Result<Code, String> {
    Ok(match code {
        "KeyA" => Code::KeyA,
        "KeyB" => Code::KeyB,
        "KeyC" => Code::KeyC,
        "KeyD" => Code::KeyD,
        "KeyE" => Code::KeyE,
        "KeyF" => Code::KeyF,
        "KeyG" => Code::KeyG,
        "KeyH" => Code::KeyH,
        "KeyI" => Code::KeyI,
        "KeyJ" => Code::KeyJ,
        "KeyK" => Code::KeyK,
        "KeyL" => Code::KeyL,
        "KeyM" => Code::KeyM,
        "KeyN" => Code::KeyN,
        "KeyO" => Code::KeyO,
        "KeyP" => Code::KeyP,
        "KeyQ" => Code::KeyQ,
        "KeyR" => Code::KeyR,
        "KeyS" => Code::KeyS,
        "KeyT" => Code::KeyT,
        "KeyU" => Code::KeyU,
        "KeyV" => Code::KeyV,
        "KeyW" => Code::KeyW,
        "KeyX" => Code::KeyX,
        "KeyY" => Code::KeyY,
        "KeyZ" => Code::KeyZ,
        "Digit0" => Code::Digit0,
        "Digit1" => Code::Digit1,
        "Digit2" => Code::Digit2,
        "Digit3" => Code::Digit3,
        "Digit4" => Code::Digit4,
        "Digit5" => Code::Digit5,
        "Digit6" => Code::Digit6,
        "Digit7" => Code::Digit7,
        "Digit8" => Code::Digit8,
        "Digit9" => Code::Digit9,
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        other => return Err(format!("不支持的全局热键键码：{other}")),
    })
}

/// 将 `CtrlOrCmd+Alt+Shift+KeyF` 解析为平台对应的 `Shortcut`。
pub fn parse_shortcut(raw: &str) -> Result<(String, Shortcut), String> {
    let normalized = validate_global_hotkey_binding(raw)?;
    let parts: Vec<&str> = normalized.split('+').collect();
    let key = *parts
        .last()
        .ok_or_else(|| "全局热键缺少主键。".to_string())?;
    let mut modifiers = Modifiers::empty();
    for part in &parts[..parts.len() - 1] {
        match *part {
            "CtrlOrCmd" => {
                #[cfg(target_os = "macos")]
                {
                    modifiers |= Modifiers::SUPER;
                }
                #[cfg(not(target_os = "macos"))]
                {
                    modifiers |= Modifiers::CONTROL;
                }
            }
            "Alt" => modifiers |= Modifiers::ALT,
            "Shift" => modifiers |= Modifiers::SHIFT,
            other => return Err(format!("不支持的修饰键：{other}")),
        }
    }
    let code = code_from_str(key)?;
    Ok((normalized, Shortcut::new(Some(modifiers), code)))
}

fn is_linux_wayland_session() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// 根据设置同步全局热键注册状态；任何失败仅写入运行态，绝不 panic。
pub fn sync_hotkey(app: &AppHandle, state: &DesktopRuntimeState, cfg: &GlobalHotkeySettings) {
    unregister_all_quietly(app);
    if !cfg.enabled {
        state.set_hotkey_status(HotkeyStatus::Disabled, None, None);
        return;
    }

    let (normalized, shortcut) = match parse_shortcut(&cfg.binding) {
        Ok(parsed) => parsed,
        Err(err) => {
            state.set_hotkey_status(HotkeyStatus::Failed, None, Some(err));
            return;
        }
    };

    let result = app
        .global_shortcut()
        .on_shortcut(shortcut, |handle, _sc, event| {
            if event.state() == ShortcutState::Pressed {
                let app_handle = handle.clone();
                std::thread::spawn(move || {
                    super::trigger_format_clipboard(&app_handle);
                });
            }
        });

    match result {
        Ok(()) => {
            state.set_hotkey_status(HotkeyStatus::Active, Some(normalized), None);
        }
        Err(_) if is_linux_wayland_session() => {
            state.set_hotkey_status(
                HotkeyStatus::Unsupported,
                Some(normalized),
                Some(
                    "当前桌面会话（Wayland）不支持应用级全局热键，仍可通过系统托盘菜单「立即排版剪贴板」使用。"
                        .to_string(),
                ),
            );
        }
        Err(_) => {
            state.set_hotkey_status(
                HotkeyStatus::Failed,
                Some(normalized),
                Some("全局热键注册失败，可能已被其他程序占用，请尝试更换组合键。".to_string()),
            );
        }
    }
}

/// 安静注销全部已注册的全局热键（用于关闭与彻底退出）。
pub fn unregister_all_quietly(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_shortcut_accepts_valid_multi_modifier_bindings() {
        let (norm, sc) = parse_shortcut("Shift+CtrlOrCmd+Alt+KeyF").expect("valid binding");
        assert_eq!(norm, "CtrlOrCmd+Alt+Shift+KeyF");
        assert_eq!(sc.key, Code::KeyF);

        let (norm_num, sc_num) = parse_shortcut("CtrlOrCmd+Shift+Digit3").expect("valid digit");
        assert_eq!(norm_num, "CtrlOrCmd+Shift+Digit3");
        assert_eq!(sc_num.key, Code::Digit3);

        let (norm_fn, sc_fn) = parse_shortcut("CtrlOrCmd+Alt+F12").expect("valid fn");
        assert_eq!(norm_fn, "CtrlOrCmd+Alt+F12");
        assert_eq!(sc_fn.key, Code::F12);
    }

    #[test]
    fn parse_shortcut_rejects_single_mod_and_blacklist() {
        assert!(parse_shortcut("CtrlOrCmd+KeyC").is_err());
        assert!(parse_shortcut("Alt+F4").is_err());
        assert!(parse_shortcut("CtrlOrCmd+Alt+Delete").is_err());
        assert!(parse_shortcut("CtrlOrCmd+Shift+Escape").is_err());
        assert!(parse_shortcut("CtrlOrCmd+Alt+Space").is_err());
    }
}
