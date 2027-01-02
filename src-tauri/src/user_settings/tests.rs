use super::*;

/// 系统临时目录内的唯一文件路径（进程 ID + 计数器），避免并行测试写覆盖。
fn temp_settings_file(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let pid = std::process::id();
    let mut path = std::env::temp_dir();
    path.push(format!("ccw-user-settings-test-{pid}-{n}-{tag}.yaml"));
    let _ = fs::remove_file(&path);
    path
}

// ---- 存储目录决策（ADR 方案 B）----

fn unique_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ccw-storage-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn exe_dir_with_existing_settings_wins_over_app_dir() {
    // 双位置并存：exe 目录已有设置文件时必须继续使用 exe 目录。
    let exe = unique_dir("exe-priority");
    let app = unique_dir("app-priority");
    fs::write(exe.join(SETTINGS_FILE_NAME), "enabled: []\n").unwrap();
    fs::write(app.join(SETTINGS_FILE_NAME), "enabled: [stale]\n").unwrap();

    let (dir, fallback) = resolve_storage_dir(Some(&exe), Some(&app));
    assert_eq!(dir, exe);
    assert!(!fallback);
    let _ = fs::remove_dir_all(&exe);
    let _ = fs::remove_dir_all(&app);
}

#[cfg(unix)]
#[test]
fn readonly_exe_dir_falls_back_to_app_data_dir() {
    use std::os::unix::fs::PermissionsExt;
    let exe = unique_dir("exe-readonly");
    let app = unique_dir("app-readonly");
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o555)).unwrap();

    let (dir, fallback) = resolve_storage_dir(Some(&exe), Some(&app));
    // 恢复权限以便清理。
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(dir, app);
    assert!(fallback);
    let _ = fs::remove_dir_all(&exe);
    let _ = fs::remove_dir_all(&app);
}

#[test]
fn writable_exe_dir_is_preferred_without_settings() {
    let exe = unique_dir("exe-fresh");
    let app = unique_dir("app-fresh");
    let (dir, fallback) = resolve_storage_dir(Some(&exe), Some(&app));
    assert_eq!(dir, exe);
    assert!(!fallback);
    let _ = fs::remove_dir_all(&exe);
    let _ = fs::remove_dir_all(&app);
}

#[test]
fn backup_or_legacy_files_also_pin_exe_dir() {
    let exe = unique_dir("exe-bak");
    let app = unique_dir("app-bak");
    fs::write(exe.join(SETTINGS_BACKUP_FILE_NAME), "enabled: []\n").unwrap();
    assert!(dir_has_any_settings(&exe));
    let (dir, fallback) = resolve_storage_dir(Some(&exe), Some(&app));
    assert_eq!(dir, exe);
    assert!(!fallback);

    let exe2 = unique_dir("exe-legacy");
    fs::write(exe2.join(LEGACY_SETTINGS_FILE_NAME), "{}").unwrap();
    let (dir2, _) = resolve_storage_dir(Some(&exe2), Some(&app));
    assert_eq!(dir2, exe2);
    let _ = fs::remove_dir_all(&exe);
    let _ = fs::remove_dir_all(&exe2);
    let _ = fs::remove_dir_all(&app);
}

#[test]
fn unwritable_everywhere_keeps_exe_dir_and_reports_save_error() {
    let exe = unique_dir("exe-both-readonly");
    let app = unique_dir("app-both-readonly");

    // 不依赖 chmod 语义：把两个候选路径替换为普通文件，确保即使
    // 测试进程以 root 运行，也无法在其下创建设置文件。
    fs::remove_dir(&exe).unwrap();
    fs::remove_dir(&app).unwrap();
    fs::write(&exe, "exe path placeholder").unwrap();
    fs::write(&app, "app path placeholder").unwrap();

    let (dir, fallback) = resolve_storage_dir(Some(&exe), Some(&app));
    // 两个候选位置都不可用时，仍维持 exe 目录决策，并返回带路径的诊断错误。
    let error = save_to(&dir.join(SETTINGS_FILE_NAME), &UserSettings::default())
        .expect_err("save should fail when storage path is a file");
    assert!(error.contains("settings parent path is not a directory"));
    assert_eq!(dir, exe);
    assert!(!fallback);
    let _ = fs::remove_file(&exe);
    let _ = fs::remove_file(&app);
}

#[test]
fn write_probe_detects_writability() {
    let dir = unique_dir("probe");
    assert!(dir_is_writable(&dir));
    // 探针文件不应残留。
    assert!(!dir_has_any_settings(&dir));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_file_returns_none() {
    let path = temp_settings_file("missing");
    assert_eq!(load_from(&path), None);
}

#[test]
fn roundtrip_preserves_fields() {
    let path = temp_settings_file("roundtrip");
    let settings = UserSettings {
        enabled: vec!["中英文之间需要增加空格".to_string()],
        last_input: "在LeanCloud上".to_string(),
        restore_last_input: true,
        theme: ThemeMode::Dark,
        font: FontFamily::Pingfang,
        editor_font_size: EditorFontSize::Large,
        ui_scale: UiScale::Small,
        output_mode: OutputMode::Manual,
        layout_mode: LayoutMode::Vertical,
        shortcuts: ShortcutSettings {
            enabled: false,
            bindings: default_shortcut_bindings(),
        },
        replacements: vec![ReplacementPair {
            from: "TODO".to_string(),
            to: "待办".to_string(),
            active: true,
            is_regex: false,
        }],
        conversion: CharacterConversion::SimplifiedToTraditional,
        user_presets: Vec::new(),
        ..UserSettings::default()
    };
    save_to(&path, &settings).expect("save should succeed");
    assert_eq!(load_from(&path), Some(settings));
    // 保存格式必须是 YAML（含键名 enabled / last_input / theme）。
    let raw = fs::read_to_string(&path).expect("settings file must be readable");
    assert!(raw.contains("enabled"));
    assert!(raw.contains("last_input"));
    assert!(raw.contains("theme"));
    assert!(raw.contains("editor_font_size"));
    assert!(raw.contains("ui_scale"));
    assert!(raw.contains("output_mode"));
    assert!(raw.contains("layout_mode"));
    assert!(raw.contains("replacements"));
    assert!(raw.contains("conversion"));
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(backup_path_for(&path));
}

#[test]
fn regional_conversion_modes_roundtrip_in_yaml() {
    for mode in [
        CharacterConversion::SimplifiedToTaiwan,
        CharacterConversion::TaiwanToSimplified,
        CharacterConversion::SimplifiedToTaiwanWithPhrases,
        CharacterConversion::TaiwanToSimplifiedWithPhrases,
        CharacterConversion::SimplifiedToHongKong,
        CharacterConversion::HongKongToSimplified,
    ] {
        let path = temp_settings_file(&format!("regional-{}", mode.as_str()));
        let settings = UserSettings {
            conversion: mode,
            ..UserSettings::default()
        };
        save_to(&path, &settings).expect("save regional conversion should succeed");
        let raw = fs::read_to_string(&path).expect("settings file must be readable");
        assert!(
            raw.contains(&format!("conversion: {}", mode.as_str())),
            "expected conversion key {} in yaml:\n{raw}",
            mode.as_str()
        );
        let loaded = load_from(&path).expect("load regional conversion should succeed");
        assert_eq!(loaded.conversion, mode);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(backup_path_for(&path));
    }
}

#[test]
fn second_save_creates_backup_of_previous_settings() {
    let path = temp_settings_file("backup");
    let backup = backup_path_for(&path);
    let first = UserSettings {
        last_input: "第一次".to_string(),
        ..UserSettings::default()
    };
    let second = UserSettings {
        last_input: "第二次".to_string(),
        ..UserSettings::default()
    };

    save_to(&path, &first).expect("first save should succeed");
    save_to(&path, &second).expect("second save should succeed");

    assert_eq!(load_from(&path), Some(second));
    assert_eq!(load_from(&backup), Some(first));
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&backup);
}

#[test]
fn temporary_paths_are_unique() {
    let path = temp_settings_file("temporary-path");
    let first = temporary_path_for(&path);
    let second = temporary_path_for(&path);
    assert_ne!(first, second);
}

#[test]
fn concurrent_saves_leave_parseable_settings_and_backup() {
    use std::sync::Arc;
    use std::thread;

    let path = Arc::new(temp_settings_file("concurrent-save"));
    let workers: Vec<_> = (0..8)
        .map(|index| {
            let path = Arc::clone(&path);
            thread::spawn(move || {
                let settings = UserSettings {
                    enabled: vec![format!("rule-{index}")],
                    restore_last_input: true,
                    last_input: format!("内容-{index}"),
                    ..UserSettings::default()
                };
                save_to(path.as_ref(), &settings)
            })
        })
        .collect();

    for worker in workers {
        worker
            .join()
            .expect("concurrent save worker must not panic")
            .expect("serialized concurrent save should succeed");
    }

    assert!(load_from(path.as_ref()).is_some());
    assert!(load_from(&backup_path_for(path.as_ref())).is_some());

    let parent = path.parent().unwrap();
    let leftovers: Vec<_> = fs::read_dir(parent)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|name| name.to_string_lossy().contains("concurrent-save"))
        .collect();
    assert_eq!(leftovers.len(), 2, "only settings and backup should remain");
    let _ = fs::remove_file(path.as_ref());
    let _ = fs::remove_file(backup_path_for(path.as_ref()));
}

#[cfg(unix)]
#[test]
fn settings_and_backup_files_use_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let path = temp_settings_file("private-permissions");
    let backup = backup_path_for(&path);
    save_to(&path, &UserSettings::default()).expect("first save should succeed");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );

    save_to(&path, &UserSettings::default()).expect("second save should succeed");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|name| name.to_string_lossy().contains("private-permissions"))
        .collect();
    assert_eq!(leftovers.len(), 2, "only settings and backup should remain");
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&backup);
}

#[cfg(unix)]
#[test]
fn symlinked_settings_target_is_rejected_without_modifying_target() {
    use std::os::unix::fs::symlink;

    let path = temp_settings_file("symlink-target");
    let target = temp_settings_file("symlink-target-real");
    fs::write(&target, "sentinel").unwrap();
    symlink(&target, &path).unwrap();

    let error = save_to(&path, &UserSettings::default()).expect_err("symlink must be rejected");
    assert!(error.contains("must not be a symbolic link"));
    assert_eq!(fs::read_to_string(&target).unwrap(), "sentinel");

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&target);
}

#[cfg(unix)]
#[test]
fn symlinked_backup_target_is_rejected_without_modifying_existing_settings() {
    use std::os::unix::fs::symlink;

    let path = temp_settings_file("symlink-backup");
    let backup = backup_path_for(&path);
    let target = temp_settings_file("symlink-backup-real");
    save_to(&path, &UserSettings::default()).expect("first save should succeed");
    fs::write(&target, "sentinel").unwrap();
    symlink(&target, &backup).unwrap();

    let error =
        save_to(&path, &UserSettings::default()).expect_err("backup symlink must be rejected");
    assert!(error.contains("settings backup path must not be a symbolic link"));
    assert!(path.is_file());
    assert_eq!(fs::read_to_string(&target).unwrap(), "sentinel");

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&backup);
    let _ = fs::remove_file(&target);
}

#[test]
fn corrupt_primary_recovers_from_backup_with_status() {
    let dir = std::env::temp_dir().join(format!(
        "ccw-settings-recover-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let path = dir.join(SETTINGS_FILE_NAME);
    let expected = UserSettings {
        last_input: "可恢复内容👍".to_string(),
        restore_last_input: true,
        ..UserSettings::default()
    };

    fs::create_dir_all(&dir).unwrap();
    save_to(&path, &expected).expect("first save should succeed");
    save_to(&path, &UserSettings::default()).expect("second save should succeed");
    fs::write(&path, "invalid: [").unwrap();

    let loaded = load_from_dir_with_status(&dir).expect("backup should be loaded");
    assert_eq!(loaded.settings, expected);
    assert_eq!(
        loaded.notices,
        vec![SettingsLoadNotice::PrimarySettingsCorruptRecoveredFromBackup]
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_to_missing_directory_returns_diagnostic_error() {
    let path = std::env::temp_dir()
        .join(format!("ccw-missing-dir-{}", std::process::id()))
        .join(SETTINGS_FILE_NAME);
    let settings = UserSettings::default();
    let error = save_to(&path, &settings).expect_err("save should fail for missing dir");
    assert!(error.contains("settings directory does not exist"));
    assert!(error.contains(SETTINGS_FILE_NAME));
}

/// 旧版 ccw-formatter-settings.json（JSON）应被自动迁移为 rules.yaml。
#[test]
fn legacy_json_settings_are_migrated() {
    let dir = std::env::temp_dir().join(format!(
        "ccw-settings-migrate-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let expected = UserSettings {
        enabled: vec!["中英文之间需要增加空格".to_string()],
        last_input: "在LeanCloud上".to_string(),
        restore_last_input: true,
        theme: ThemeMode::Light,
        font: FontFamily::System,
        editor_font_size: EditorFontSize::Normal,
        ui_scale: UiScale::Normal,
        output_mode: OutputMode::Realtime,
        layout_mode: LayoutMode::Auto,
        shortcuts: ShortcutSettings::default(),
        replacements: Vec::new(),
        conversion: CharacterConversion::None,
        user_presets: Vec::new(),
        ..UserSettings::default()
    };
    fs::write(
        dir.join(LEGACY_SETTINGS_FILE_NAME),
        serde_json::to_string(&expected).unwrap(),
    )
    .unwrap();
    assert_eq!(load_from_dir(&dir), Some(expected.clone()));
    // 迁移后 rules.yaml 存在且内容一致；旧 JSON 不再被读取。
    let migrated = load_from(&dir.join(SETTINGS_FILE_NAME)).expect("rules.yaml should exist");
    assert_eq!(migrated, expected);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn legacy_settings_report_migration_notice() {
    let dir = std::env::temp_dir().join(format!(
        "ccw-settings-notice-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(LEGACY_SETTINGS_FILE_NAME),
        serde_json::to_string(&UserSettings::default()).unwrap(),
    )
    .unwrap();
    let loaded = load_from_dir_with_status(&dir).expect("legacy settings should load");
    assert_eq!(
        loaded.notices,
        vec![SettingsLoadNotice::LegacySettingsDetected]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_primary_and_backup_report_both_notices() {
    let dir =
        std::env::temp_dir().join(format!("ccw-settings-corrupt-both-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(SETTINGS_FILE_NAME), "invalid: [").unwrap();
    fs::write(dir.join(SETTINGS_BACKUP_FILE_NAME), "invalid: [").unwrap();
    let loaded = load_from_dir_with_status(&dir).expect("corrupt files should report status");
    assert_eq!(
        loaded.notices,
        vec![
            SettingsLoadNotice::PrimarySettingsCorruptNoUsableBackup,
            SettingsLoadNotice::BackupSettingsCorrupt
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn input_privacy_defaults_off_and_enforced() {
    // 旧版 YAML 无 restore_last_input 字段：serde default 必须为 false（隐私优先）。
    let path = temp_settings_file("input-privacy-default");
    fs::write(&path, "enabled: []\nlast_input: '敏感正文'\n").unwrap();
    let loaded = load_from(&path).expect("should parse");
    assert!(!loaded.restore_last_input);

    // 关闭恢复时：enforce 必须清空正文。
    let mut settings = loaded;
    assert_eq!(settings.last_input, "敏感正文");
    enforce_input_privacy(&mut settings);
    assert_eq!(settings.last_input, "");

    // 开启恢复时：正文原样保留。
    let mut opt_in = UserSettings {
        last_input: "保留正文".to_string(),
        restore_last_input: true,
        ..UserSettings::default()
    };
    enforce_input_privacy(&mut opt_in);
    assert_eq!(opt_in.last_input, "保留正文");

    // 落盘归一化：关闭恢复保存后，文件中的 last_input 必须为空。
    let path = temp_settings_file("input-privacy-save");
    let mut saved = UserSettings {
        last_input: "不应落盘".to_string(),
        restore_last_input: false,
        ..UserSettings::default()
    };
    enforce_input_privacy(&mut saved);
    save_to(&path, &saved).expect("save should succeed");
    let reloaded = load_from(&path).expect("reload should parse");
    assert_eq!(reloaded.last_input, "");
    assert!(!reloaded.restore_last_input);
}

#[test]
fn old_yaml_defaults_new_display_settings() {
    let path = temp_settings_file("display-defaults");
    fs::write(&path, "enabled: []\nlast_input: ''\n").unwrap();
    let loaded = load_from(&path).expect("old yaml should parse");
    assert_eq!(loaded.editor_font_size, EditorFontSize::Normal);
    assert_eq!(loaded.ui_scale, UiScale::Normal);
    let _ = fs::remove_file(&path);
}

#[test]
fn corrupt_file_returns_none() {
    let path = temp_settings_file("corrupt");
    fs::write(&path, "not json {{{\"").unwrap();
    assert_eq!(load_from(&path), None);
    let _ = fs::remove_file(&path);
}

#[test]
fn oversized_settings_are_rejected_before_use() {
    let path = temp_settings_file("oversized-file");
    fs::write(&path, "x".repeat((MAX_SETTINGS_FILE_BYTES + 1) as usize)).unwrap();
    assert_eq!(load_from(&path), None);
    let _ = fs::remove_file(&path);

    let path = temp_settings_file("oversized-replacements");
    let settings = UserSettings {
        replacements: vec![ReplacementPair::default(); MAX_REPLACEMENTS + 1],
        ..UserSettings::default()
    };
    fs::write(&path, serde_yaml::to_string(&settings).unwrap()).unwrap();
    assert_eq!(load_from(&path), None);
    let _ = fs::remove_file(&path);
}

#[test]
fn oversized_shortcut_binding_is_rejected() {
    let settings = UserSettings {
        shortcuts: ShortcutSettings {
            bindings: std::collections::BTreeMap::from([(
                "format_now".to_string(),
                "x".repeat(MAX_SHORTCUT_BINDING_BYTES + 1),
            )]),
            ..ShortcutSettings::default()
        },
        ..UserSettings::default()
    };
    assert!(validate_user_settings(&settings).is_err());
}

#[test]
fn partial_json_fills_defaults() {
    let path = temp_settings_file("partial");
    fs::write(&path, r#"{"enabled": ["a"]}"#).unwrap();
    let loaded = load_from(&path).expect("should parse");
    assert_eq!(loaded.enabled, vec!["a".to_string()]);
    assert_eq!(loaded.last_input, "");
    assert_eq!(loaded.theme, ThemeMode::System);
    assert_eq!(loaded.font, FontFamily::System);
    let _ = fs::remove_file(&path);
}

/// UTF-8 回归：设置文件必须以 UTF-8 写入/读回，emoji 与 CJK 不损坏。
#[test]
fn roundtrip_preserves_utf8_multibyte() {
    let path = temp_settings_file("utf8");
    let settings = UserSettings {
        enabled: vec![
            "中英文之间需要增加空格".to_string(),
            "简体中文使用直角引号".to_string(),
        ],
        last_input: "在LeanCloud上，花了5000元👍𠀀".to_string(),
        restore_last_input: true,
        theme: ThemeMode::Dark,
        font: FontFamily::NotoSansCjk,
        editor_font_size: EditorFontSize::Normal,
        ui_scale: UiScale::Normal,
        output_mode: OutputMode::Realtime,
        layout_mode: LayoutMode::Auto,
        shortcuts: ShortcutSettings {
            enabled: true,
            bindings: default_shortcut_bindings(),
        },
        replacements: Vec::new(),
        conversion: CharacterConversion::None,
        user_presets: Vec::new(),
        ..UserSettings::default()
    };
    save_to(&path, &settings).expect("save should succeed");
    // 文件字节必须是合法 UTF-8 且包含原始字符。
    let raw = fs::read_to_string(&path).expect("settings file must be valid UTF-8");
    assert!(raw.contains("在LeanCloud上，花了5000元👍𠀀"));
    assert_eq!(load_from(&path), Some(settings));
    let _ = fs::remove_file(&path);
}

/// 无 theme 字段的旧版设置应默认回退为 System。
#[test]
fn theme_defaults_to_system() {
    let path = temp_settings_file("theme-default");
    fs::write(&path, "enabled: ['rule-a']\nlast_input: 'test'\n").unwrap();
    let loaded = load_from(&path).expect("should parse");
    assert_eq!(loaded.theme, ThemeMode::System);
    let _ = fs::remove_file(&path);
}

/// 缺少 shortcuts 字段的旧 YAML 应默认启用并使用内置绑定。
#[test]
fn old_yaml_defaults_shortcuts_enabled() {
    let path = temp_settings_file("shortcuts-default");
    fs::write(&path, "enabled: []\nlast_input: ''\n").unwrap();
    let loaded = load_from(&path).expect("old yaml should parse");
    assert!(loaded.shortcuts.enabled);
    assert_eq!(loaded.shortcuts.bindings, default_shortcut_bindings());
    let _ = fs::remove_file(&path);
}

/// 总开关与自定义绑定必须完整 round-trip。
#[test]
fn shortcut_settings_roundtrip() {
    let path = temp_settings_file("shortcuts-roundtrip");
    let mut settings = UserSettings::default();
    settings.shortcuts.enabled = false;
    settings
        .shortcuts
        .bindings
        .insert("format_now".to_string(), "CtrlOrCmd+Shift+KeyF".to_string());
    save_to(&path, &settings).expect("save should succeed");
    let loaded = load_from(&path).expect("should parse");
    assert_eq!(loaded.shortcuts, settings.shortcuts);
    let raw = fs::read_to_string(&path).expect("settings file must be readable");
    assert!(raw.contains("shortcuts"));
    assert!(raw.contains("CtrlOrCmd+Shift+KeyF"));
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(backup_path_for(&path));
}

/// 仅有 enabled、缺失 bindings 的 shortcuts 字段应补齐默认绑定。
#[test]
fn partial_shortcuts_fill_default_bindings() {
    let path = temp_settings_file("shortcuts-partial");
    fs::write(
        &path,
        "enabled: []\nlast_input: ''\nshortcuts:\n  enabled: false\n",
    )
    .unwrap();
    let loaded = load_from(&path).expect("should parse");
    assert!(!loaded.shortcuts.enabled);
    assert_eq!(loaded.shortcuts.bindings, default_shortcut_bindings());
    let _ = fs::remove_file(&path);
}

#[test]
fn empty_user_presets_omitted_from_yaml_and_regex_false_omitted() {
    let path = temp_settings_file("omit-defaults");
    let settings = UserSettings {
        replacements: vec![ReplacementPair {
            from: "a".to_string(),
            to: "b".to_string(),
            active: true,
            is_regex: false,
        }],
        ..UserSettings::default()
    };
    save_to(&path, &settings).expect("save should succeed");
    let raw = fs::read_to_string(&path).expect("readable");
    assert!(!raw.contains("user_presets"));
    assert!(!raw.contains("is_regex"));
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(backup_path_for(&path));
}

#[test]
fn user_presets_sanitize_reports_notice_without_corrupting_file() {
    let dir = unique_dir("presets-sanitize");
    let path = dir.join(SETTINGS_FILE_NAME);
    let yaml = concat!(
        "enabled: [spacing.cjk-latin]\n",
        "last_input: 'secret'\n",
        "user_presets:\n",
        "  - name: '  公众号排版  '\n",
        "    enabled: [中英文之间需要增加空格, unknown.rule]\n",
        "  - name: '公众号排版'\n",
        "    enabled: []\n",
        "  - name: 'copywriting'\n",
        "    enabled: []\n",
        "  - name: 'PDF 清洗'\n",
        "    enabled: []\n",
        "  - name: 'user:bad'\n",
        "    enabled: []\n",
        "  - name: ''\n",
        "    enabled: []\n",
    );
    fs::write(&path, yaml).unwrap();
    let loaded = load_from_dir_with_status(&dir).expect("should not be treated as corrupt");
    assert_eq!(loaded.settings.last_input, "");
    assert_eq!(loaded.settings.user_presets.len(), 1);
    assert_eq!(loaded.settings.user_presets[0].name, "公众号排版");
    assert_eq!(
        loaded.settings.user_presets[0].enabled,
        vec!["spacing.cjk-latin".to_string()]
    );
    assert_eq!(
        loaded.notices,
        vec![SettingsLoadNotice::UserPresetsSanitized]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn user_presets_validate_name_and_soft_hard_limits() {
    assert!(validate_preset_name("我的预设").is_ok());
    assert!(validate_preset_name("").is_err());
    assert!(validate_preset_name("a".repeat(MAX_USER_PRESET_NAME_CHARS + 1).as_str()).is_err());
    assert!(validate_preset_name("bad\nname").is_err());
    assert!(validate_preset_name("user:custom").is_err());
    assert!(validate_preset_name("technical-docs").is_err());
    assert!(validate_preset_name("技术文档").is_err());
    assert!(validate_preset_name_with_existing("Demo", &["demo".to_string()]).is_err());

    let mut settings = UserSettings {
        user_presets: (0..25)
            .map(|i| UserPreset {
                name: format!("preset-{i}"),
                enabled: Vec::new(),
                replacements: Vec::new(),
                conversion: CharacterConversion::None,
            })
            .collect(),
        ..UserSettings::default()
    };
    let notices = sanitize_user_settings(&mut settings);
    assert_eq!(settings.user_presets.len(), MAX_USER_PRESETS);
    assert_eq!(notices, vec![SettingsLoadNotice::UserPresetsSanitized]);

    let hard_fail = UserSettings {
        user_presets: (0..(MAX_USER_PRESETS_HARD + 1))
            .map(|i| UserPreset {
                name: format!("p-{i}"),
                enabled: Vec::new(),
                replacements: Vec::new(),
                conversion: CharacterConversion::None,
            })
            .collect(),
        ..UserSettings::default()
    };
    assert!(validate_user_settings(&hard_fail).is_err());
}

#[test]
fn save_to_rejects_serialized_yaml_over_2mib() {
    let path = temp_settings_file("save-oversized-yaml");
    let big = "a".repeat(MAX_REPLACEMENT_FIELD_BYTES);
    let settings = UserSettings {
        replacements: vec![
            ReplacementPair {
                from: big.clone(),
                to: big,
                active: true,
                is_regex: false,
            };
            100
        ],
        ..UserSettings::default()
    };
    let err = save_to(&path, &settings).expect_err("must reject > 2 MiB yaml");
    assert!(err.contains("exceed the 2 MiB limit"), "err={err}");
    let _ = fs::remove_file(&path);
}

#[test]
fn invalid_regex_in_settings_still_loads_and_saves() {
    let path = temp_settings_file("invalid-regex-roundtrip");
    let settings = UserSettings {
        replacements: vec![ReplacementPair {
            from: "(unclosed".to_string(),
            to: "$9".to_string(),
            active: true,
            is_regex: true,
        }],
        ..UserSettings::default()
    };
    save_to(&path, &settings).expect("settings layer must not compile regex");
    let loaded = load_from(&path).expect("settings layer must load invalid regex");
    assert_eq!(loaded.replacements, settings.replacements);
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(backup_path_for(&path));
}
