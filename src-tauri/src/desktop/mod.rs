//! 桌面端原生能力（显式全局热键、单次剪贴板排版、系统托盘与退出清理）。
//!
//! 安全红线：
//! - 严禁后台剪贴板轮询或 OS 监听；仅在用户显式触发热键或点击托盘菜单/命令时读取一次；
//! - 空/非文本/超 1 MiB/引擎报错/无改动时绝不覆盖用户剪贴板；
//! - 启动时热键或托盘初始化失败绝不 panic，也不阻塞主窗口启动。

pub mod clipboard_ops;
pub mod drag_drop;
pub mod hotkey;
pub mod tray;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};

use crate::user_settings::{self, UserSettings};
pub use clipboard_ops::{ClipboardFormatOutcome, ClipboardFormatStatus};
pub use hotkey::HotkeyStatus;

/// 前端监听的轻量剪贴板排版结果事件名（载荷不含剪贴板正文）。
pub const CLIPBOARD_FORMAT_EVENT: &str = "clipboard-format-result";

/// 托盘切换预设后向主窗口广播的轻量配置同步事件名（载荷绝不含用户正文）。
pub const SETTINGS_SYNCED_FROM_TRAY_EVENT: &str = "settings-synced-from-tray";

/// 托盘切换预设后向主窗口广播的配置快照（仅含排版规则/替换/转换，绝不含 `last_input`）。
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct TraySyncedSettings {
    pub enabled: Vec<String>,
    pub replacements: Vec<crate::engine::ReplacementPair>,
    pub conversion: crate::engine::CharacterConversion,
}

impl TraySyncedSettings {
    pub fn from_settings(settings: &UserSettings) -> Self {
        Self {
            enabled: settings.enabled.clone(),
            replacements: settings.replacements.clone(),
            conversion: settings.conversion,
        }
    }
}

/// 连续触发节流窗口（毫秒），防止长按热键连发。
const TRIGGER_DEBOUNCE_MS: u64 = 250;

/// 只读桌面运行态快照，供前端设置面板展示。
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopRuntimeStatus {
    pub tray_active: bool,
    pub tray_error: Option<String>,
    pub hotkey_status: HotkeyStatus,
    pub hotkey_binding: Option<String>,
    pub hotkey_error: Option<String>,
}

/// 进程级桌面运行态（由 Tauri `manage` 托管）。
pub struct DesktopRuntimeState {
    settings: Mutex<UserSettings>,
    tray_active: AtomicBool,
    tray_error: Mutex<Option<String>>,
    hotkey_status: Mutex<HotkeyStatus>,
    hotkey_binding: Mutex<Option<String>>,
    hotkey_error: Mutex<Option<String>>,
    is_exiting: AtomicBool,
    formatting_busy: AtomicBool,
    last_trigger_ms: AtomicU64,
}

impl DesktopRuntimeState {
    pub fn new(initial: UserSettings) -> Self {
        Self {
            settings: Mutex::new(initial),
            tray_active: AtomicBool::new(false),
            tray_error: Mutex::new(None),
            hotkey_status: Mutex::new(HotkeyStatus::Disabled),
            hotkey_binding: Mutex::new(None),
            hotkey_error: Mutex::new(None),
            is_exiting: AtomicBool::new(false),
            formatting_busy: AtomicBool::new(false),
            last_trigger_ms: AtomicU64::new(0),
        }
    }

    pub fn settings_snapshot(&self) -> UserSettings {
        self.settings
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn update_settings_snapshot(&self, settings: UserSettings) {
        if let Ok(mut guard) = self.settings.lock() {
            *guard = settings;
        }
    }

    pub fn set_tray_status(&self, active: bool, error: Option<String>) {
        self.tray_active.store(active, Ordering::SeqCst);
        if let Ok(mut guard) = self.tray_error.lock() {
            *guard = error;
        }
    }

    pub fn set_hotkey_status(
        &self,
        status: HotkeyStatus,
        binding: Option<String>,
        error: Option<String>,
    ) {
        if let Ok(mut guard) = self.hotkey_status.lock() {
            *guard = status;
        }
        if let Ok(mut guard) = self.hotkey_binding.lock() {
            *guard = binding;
        }
        if let Ok(mut guard) = self.hotkey_error.lock() {
            *guard = error;
        }
    }

    /// 仅当托盘确实已创建且用户显式开启 `close_to_tray` 时，才拦截关闭请求隐藏到托盘。
    /// 避免托盘初始化失败时隐藏主窗口导致进程失联。
    pub fn effective_close_to_tray(&self) -> bool {
        if !self.tray_active.load(Ordering::SeqCst) {
            return false;
        }
        self.settings
            .lock()
            .map(|s| s.tray.enabled && s.tray.close_to_tray)
            .unwrap_or(false)
    }

    pub fn mark_exiting(&self) {
        self.is_exiting.store(true, Ordering::SeqCst);
    }

    pub fn is_exiting(&self) -> bool {
        self.is_exiting.load(Ordering::SeqCst)
    }

    pub fn status_snapshot(&self) -> DesktopRuntimeStatus {
        DesktopRuntimeStatus {
            tray_active: self.tray_active.load(Ordering::SeqCst),
            tray_error: self.tray_error.lock().ok().and_then(|g| g.clone()),
            hotkey_status: self
                .hotkey_status
                .lock()
                .map(|g| *g)
                .unwrap_or(HotkeyStatus::Disabled),
            hotkey_binding: self.hotkey_binding.lock().ok().and_then(|g| g.clone()),
            hotkey_error: self.hotkey_error.lock().ok().and_then(|g| g.clone()),
        }
    }

    fn try_begin_trigger(&self) -> Option<TriggerGuard<'_>> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let prev = self.last_trigger_ms.load(Ordering::SeqCst);
        if now_ms.saturating_sub(prev) < TRIGGER_DEBOUNCE_MS {
            return None;
        }
        if self
            .formatting_busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return None;
        }
        self.last_trigger_ms.store(now_ms, Ordering::SeqCst);
        Some(TriggerGuard {
            flag: &self.formatting_busy,
        })
    }
}

struct TriggerGuard<'a> {
    flag: &'a AtomicBool,
}

impl Drop for TriggerGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

/// 启动阶段装配托管状态、系统托盘与全局热键。任何失败仅记录运行态，绝不 panic。
pub fn setup(app: &AppHandle) {
    let initial = user_settings::load_with_status()
        .map(|loaded| loaded.settings)
        .unwrap_or_default();
    let state = DesktopRuntimeState::new(initial.clone());
    app.manage(state);
    sync_from_settings(app, &initial);
}

/// 在设置保存或启动后同步托盘与全局热键状态。
pub fn sync_from_settings(app: &AppHandle, settings: &UserSettings) {
    let Some(state) = app.try_state::<DesktopRuntimeState>() else {
        return;
    };
    state.update_settings_snapshot(settings.clone());
    tray::sync_tray(app, state.inner(), settings);
    hotkey::sync_hotkey(app, state.inner(), &settings.global_hotkey);
}

/// 托盘点击预设项时应用预设：单次落盘、刷新运行态与托盘菜单，并向主窗口广播轻量配置快照。
/// 前端收到 `SETTINGS_SYNCED_FROM_TRAY_EVENT` 后仅更新内存态与重排，绝不触发回写。
pub fn apply_preset_from_tray(app: &AppHandle, menu_id: &str) {
    let Some(state) = app.try_state::<DesktopRuntimeState>() else {
        return;
    };
    let current = state.settings_snapshot();
    let Some((mut next, preset_name)) = tray::apply_preset_by_menu_id(&current, menu_id) else {
        return;
    };
    let _ = user_settings::sanitize_user_settings(&mut next);
    if user_settings::validate_user_settings(&next).is_err() {
        return;
    }
    if user_settings::save(&next).is_err() {
        tray::update_tooltip(app, "文案净排 — 切换预设保存失败");
        tray::sync_tray(app, state.inner(), &current);
        return;
    }
    state.update_settings_snapshot(next.clone());
    tray::sync_tray(app, state.inner(), &next);
    tray::update_tooltip(app, &format!("文案净排 — 已切换预设：{preset_name}"));
    if let Some(window) = app.get_webview_window("main") {
        let payload = TraySyncedSettings::from_settings(&next);
        let _ = window.emit(SETTINGS_SYNCED_FROM_TRAY_EVENT, payload);
    }
}

/// 显式执行一次剪贴板排版，并通过双通道（托盘 Tooltip + 窗口 Event Toast）反馈结果。
pub fn trigger_format_clipboard(app: &AppHandle) -> ClipboardFormatOutcome {
    let Some(state) = app.try_state::<DesktopRuntimeState>() else {
        return ClipboardFormatOutcome::error("internal", "桌面运行时未就绪。");
    };
    let Some(_guard) = state.try_begin_trigger() else {
        return ClipboardFormatOutcome::busy();
    };
    let settings = state.settings_snapshot();
    let outcome = match clipboard_ops::ArboardClipboard::new() {
        Ok(mut provider) => clipboard_ops::format_clipboard_once(&mut provider, &settings),
        Err(err) => ClipboardFormatOutcome::error("clipboard_read_failed", err),
    };
    emit_feedback(app, &outcome);
    outcome
}

fn emit_feedback(app: &AppHandle, outcome: &ClipboardFormatOutcome) {
    if outcome.status != ClipboardFormatStatus::Busy {
        let tooltip = format!("文案净排 — {}", outcome.message);
        tray::update_tooltip(app, &tooltip);
    }
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.emit(CLIPBOARD_FORMAT_EVENT, outcome);
        }
    }
}

/// 彻底退出时释放全局热键与系统托盘，确保无残留。
pub fn cleanup_on_exit(app: &AppHandle) {
    if let Some(state) = app.try_state::<DesktopRuntimeState>() {
        state.mark_exiting();
        state.set_tray_status(false, None);
        state.set_hotkey_status(HotkeyStatus::Disabled, None, None);
    }
    hotkey::unregister_all_quietly(app);
    tray::remove_tray_quietly(app);
}

/// 托盘「退出文案净排」菜单动作。
pub fn quit_application(app: &AppHandle) {
    cleanup_on_exit(app);
    app.exit(0);
}

/// 窗口事件统一入口：处理关闭到托盘与主窗口原生文件拖放。
pub fn handle_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            let app = window.app_handle();
            if let Some(state) = app.try_state::<DesktopRuntimeState>() {
                if !state.is_exiting() && state.effective_close_to_tray() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        }
        WindowEvent::DragDrop(drag_drop_event) => {
            drag_drop::handle_drag_drop_event(window, drag_drop_event);
        }
        _ => {}
    }
}

/// 唤醒并聚焦主窗口。
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 切换主窗口显示/隐藏。
pub fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_synced_settings_payload_excludes_user_input() {
        let settings = UserSettings {
            enabled: vec!["spacing.cjk-latin".to_string()],
            last_input: "机密正文绝不可进入托盘同步事件".to_string(),
            restore_last_input: true,
            ..UserSettings::default()
        };
        let payload = TraySyncedSettings::from_settings(&settings);
        let json = serde_json::to_value(&payload).expect("serialize TraySyncedSettings");
        assert_eq!(json["enabled"], serde_json::json!(["spacing.cjk-latin"]));
        assert!(json.get("last_input").is_none());
        assert!(json.get("lastInput").is_none());
    }

    #[test]
    fn runtime_state_updates_snapshot_after_tray_preset_application() {
        let initial = UserSettings {
            enabled: crate::engine::enabled_defaults(),
            ..UserSettings::default()
        };
        let state = DesktopRuntimeState::new(initial);
        let current = state.settings_snapshot();
        let (next, name) =
            tray::apply_preset_by_menu_id(&current, "tray_preset:builtin:technical-docs")
                .expect("technical-docs preset should resolve");
        assert_eq!(name, "技术文档");
        state.update_settings_snapshot(next.clone());
        let updated = state.settings_snapshot();
        assert_eq!(updated.enabled, next.enabled);
        assert_eq!(
            tray::active_preset_menu_id(&updated).as_deref(),
            Some("tray_preset:builtin:technical-docs")
        );
    }
}
