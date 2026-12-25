// Tauri 2 应用装配：纯 Rust 实现（engine + user_settings），
// 不依赖任何 Python / PyO3，也不受历史 12 条规则清单的架构约束。

#[cfg(feature = "desktop")]
mod commands;
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(feature = "desktop")]
mod file_io;

pub mod cli;
pub mod clipboard;
pub mod engine;
pub mod shared_config;
mod user_settings;

#[cfg(all(feature = "e2e-wdio", feature = "e2e-webdriver"))]
compile_error!("e2e-wdio and e2e-webdriver cannot be enabled together");

#[cfg(feature = "tui")]
pub mod tui;

#[cfg(feature = "desktop")]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());

    #[cfg(feature = "e2e-wdio")]
    let builder = builder
        .plugin(tauri_plugin_wdio::init())
        .plugin(tauri_plugin_wdio_webdriver::init());

    #[cfg(feature = "e2e-webdriver")]
    let builder = builder.plugin(tauri_plugin_webdriver::init());

    builder
        .setup(|app| {
            desktop::setup(app.handle());
            Ok(())
        })
        .on_window_event(desktop::handle_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_build_capabilities,
            commands::format_text,
            commands::format_text_detailed,
            commands::get_rules,
            commands::get_enabled_defaults,
            commands::get_presets,
            commands::get_user_settings,
            commands::get_settings_path,
            commands::save_user_settings,
            commands::validate_replacements,
            commands::validate_user_preset_name,
            commands::export_user_presets_json,
            commands::import_user_presets_json,
            commands::import_text_file,
            commands::export_text_file,
            commands::get_desktop_runtime_status,
            commands::format_clipboard_now,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                desktop::cleanup_on_exit(app_handle);
            }
        });
}
