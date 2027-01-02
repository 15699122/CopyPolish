use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

static DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_copypolish")
}

/// 向子进程 `stdin` 写入测试输入并在写入后立即关闭管道；
/// 若子进程因参数/能力校验早退而提前关闭管道，容忍 `BrokenPipe`，其余 I/O 错误直接 panic。
fn write_stdin_allow_broken_pipe(child: &mut Child, input: &str) {
    if let Some(mut stdin) = child.stdin.take() {
        match stdin.write_all(input.as_bytes()) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::BrokenPipe => {}
            Err(err) => panic!("write stdin failed: {err}"),
        }
    }
}

fn unique_dir(tag: &str) -> PathBuf {
    let seq = DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "copypolish-cli-it-{tag}-{}-{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create integration test dir");
    dir
}

#[test]
fn check_mode_returns_0_for_clean_1_for_dirty_and_2_for_errors() {
    let dir = unique_dir("check-exit-codes");
    let clean = dir.join("clean.md");
    let dirty = dir.join("dirty.md");
    fs::write(&clean, "在 GitHub 上，花了 5000 元。\n").unwrap();
    fs::write(&dirty, "在GitHub上，花了5000元。\n").unwrap();

    // 无改动 -> 退出码 0
    let ok = Command::new(cli_bin())
        .args(["--check", "--no-config"])
        .arg(&clean)
        .output()
        .expect("run copypolish-tui --check clean");
    assert_eq!(ok.status.code(), Some(0));
    assert!(ok.stdout.is_empty(), "check mode must not print body");
    assert!(String::from_utf8_lossy(&ok.stderr).contains("检查通过"));

    // 有改动 -> 退出码 1，stderr 打印命中摘要
    let fail = Command::new(cli_bin())
        .args(["--check", "--no-config"])
        .arg(&dirty)
        .output()
        .expect("run copypolish-tui --check dirty");
    assert_eq!(fail.status.code(), Some(1));
    assert!(fail.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&fail.stderr);
    assert!(stderr.contains("需要排版"), "stderr: {stderr}");
    assert!(stderr.contains("spacing.cjk-latin"), "stderr: {stderr}");

    // 参数冲突 -> 退出码 2
    let conflict = Command::new(cli_bin())
        .args(["--check", "--in-place", "--no-config"])
        .arg(&dirty)
        .output()
        .expect("run conflicting flags");
    assert_eq!(conflict.status.code(), Some(2));

    // 缺失文件 -> 退出码 2
    let missing = Command::new(cli_bin())
        .args(["--check", "--no-config"])
        .arg(dir.join("does-not-exist.md"))
        .output()
        .expect("run missing file");
    assert_eq!(missing.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn diff_and_stats_follow_stdout_stderr_contract() {
    let dir = unique_dir("diff-and-stats");
    let doc = dir.join("article.md");
    fs::write(&doc, "在LeanCloud上，花了5000元\n").unwrap();

    // --check --diff -> unified diff 到 stdout，摘要到 stderr，退出码 1
    let diff_out = Command::new(cli_bin())
        .args(["--check", "--diff", "--no-config"])
        .arg(&doc)
        .output()
        .expect("run --check --diff");
    assert_eq!(diff_out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&diff_out.stdout);
    assert!(stdout.contains("--- a/"), "stdout: {stdout}");
    assert!(stdout.contains("+++ b/"), "stdout: {stdout}");
    assert!(
        stdout.contains("-在LeanCloud上，花了5000元"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("+在 LeanCloud 上，花了 5000 元"),
        "stdout: {stdout}"
    );

    // --check --stats=json -> JSON 到 stdout，摘要到 stderr，退出码 1
    let json_out = Command::new(cli_bin())
        .args(["--check", "--stats=json", "--no-config"])
        .arg(&doc)
        .output()
        .expect("run --check --stats=json");
    assert_eq!(json_out.status.code(), Some(1));
    let parsed: serde_json::Value =
        serde_json::from_slice(&json_out.stdout).expect("stdout must be valid JSON");
    assert_eq!(parsed["filesChecked"], 1);
    assert_eq!(parsed["filesChanged"], 1);
    assert!(parsed["ruleHits"].as_array().is_some_and(|a| !a.is_empty()));

    // --stdin --stats=json -> 正文到 stdout，JSON 到 stderr，退出码 0
    let mut child = Command::new(cli_bin())
        .args(["--stdin", "--stats=json", "--no-config"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn --stdin --stats=json");
    write_stdin_allow_broken_pipe(&mut child, "在GitHub上");
    let stdin_out = child.wait_with_output().unwrap();
    assert_eq!(stdin_out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&stdin_out.stdout).trim(),
        "在 GitHub 上"
    );
    let stderr_json: serde_json::Value =
        serde_json::from_slice(&stdin_out.stderr).expect("stderr must contain valid JSON");
    assert_eq!(stderr_json["filesChanged"], 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn in_place_batch_preserves_crlf_and_clean_mtime_and_skips_ignored_entries() {
    let dir = unique_dir("in-place-batch");
    let dirty_crlf = dir.join("dirty.md");
    let clean = dir.join("clean.md");
    let custom_ext = dir.join("note.custom");
    let binary_txt = dir.join("bin.txt");
    let hidden_dir = dir.join(".git");
    fs::create_dir_all(&hidden_dir).unwrap();
    let hidden_md = hidden_dir.join("ignored.md");

    fs::write(&dirty_crlf, "第一行在GitHub上\r\n第二行花了5000元\r\n").unwrap();
    fs::write(&clean, "无需改动的内容\n").unwrap();
    fs::write(&custom_ext, "在GitHub上\n").unwrap();
    fs::write(&binary_txt, [0x61, 0x00, 0xff]).unwrap();
    fs::write(&hidden_md, "在GitHub上\n").unwrap();

    let clean_mtime_before = fs::metadata(&clean).unwrap().modified().unwrap();
    // 确保文件系统时间戳粒度可区分写与不写
    thread::sleep(Duration::from_millis(50));

    let out = Command::new(cli_bin())
        .args(["--in-place", "--stats=json", "--no-config"])
        .arg(&dir)
        .output()
        .expect("run --in-place on dir");
    assert_eq!(out.status.code(), Some(0));

    // CRLF 文件被原子更新且保留 \r\n
    assert_eq!(
        fs::read_to_string(&dirty_crlf).unwrap(),
        "第一行在 GitHub 上\r\n第二行花了 5000 元\r\n"
    );
    // 无改动文件 mtime 保持不变
    let clean_mtime_after = fs::metadata(&clean).unwrap().modified().unwrap();
    assert_eq!(clean_mtime_before, clean_mtime_after);
    // 非白名单扩展名与隐藏目录未被触碰
    assert_eq!(fs::read_to_string(&custom_ext).unwrap(), "在GitHub上\n");
    assert_eq!(fs::read_to_string(&hidden_md).unwrap(), "在GitHub上\n");
    // 二进制文件跳过并有提示
    assert!(String::from_utf8_lossy(&out.stderr).contains("跳过二进制文件"));

    // 使用 --ext custom 覆盖白名单后可处理 .custom 文件
    let custom_out = Command::new(cli_bin())
        .args(["--in-place", "--ext", "custom", "--no-config"])
        .arg(&dir)
        .output()
        .expect("run --in-place --ext custom");
    assert_eq!(custom_out.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&custom_ext).unwrap(), "在 GitHub 上\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn oversized_diff_degrades_gracefully_and_preserves_check_exit_code() {
    let dir = unique_dir("oversized-diff");
    let big = dir.join("big.md");
    let mut content = String::with_capacity(210_000 * 3);
    content.push_str("在GitHub上\n");
    for _ in 0..205_000 {
        content.push('中');
    }
    fs::write(&big, &content).unwrap();

    let out = Command::new(cli_bin())
        .args(["--check", "--diff", "--no-config"])
        .arg(&big)
        .output()
        .expect("run oversized --check --diff");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "oversized diff should be skipped");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("已跳过 unified diff 渲染"),
        "stderr: {stderr}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn in_place_rejects_symlink_while_readonly_allows_explicit_file_symlink() {
    use std::os::unix::fs::symlink;

    let dir = unique_dir("unix-symlink");
    let real = dir.join("real.md");
    let link = dir.join("link.md");
    fs::write(&real, "在GitHub上\n").unwrap();
    symlink(&real, &link).expect("create symlink");

    // --in-place 拒绝符号链接，退出码 2，且原文件不被改写
    let rejected = Command::new(cli_bin())
        .args(["--in-place", "--no-config"])
        .arg(&link)
        .output()
        .expect("run --in-place on symlink");
    assert_eq!(rejected.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&real).unwrap(), "在GitHub上\n");

    // 只读模式允许显式 --input <symlink>
    let readonly = Command::new(cli_bin())
        .args(["--check", "--no-config", "--input"])
        .arg(&link)
        .output()
        .expect("run --check on symlink");
    assert_eq!(readonly.status.code(), Some(1));

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn windows_junction_is_rejected_for_in_place_and_skipped_in_walk() {
    let dir = unique_dir("win-junction");
    let target_dir = dir.join("real_sub");
    let walk_root = dir.join("walk_root");
    fs::create_dir_all(&target_dir).unwrap();
    fs::create_dir_all(&walk_root).unwrap();
    let real_file = target_dir.join("doc.md");
    fs::write(&real_file, "在GitHub上\n").unwrap();

    let junction = walk_root.join("linked_sub");
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction)
        .arg(&target_dir)
        .status()
        .expect("create NTFS junction");
    assert!(
        status.success(),
        "mklink /J should succeed without elevation"
    );

    // 显式传入 junction + --in-place 必须拒绝（退出码 2）
    let rejected = Command::new(cli_bin())
        .args(["--in-place", "--no-config"])
        .arg(&junction)
        .output()
        .expect("run --in-place on junction");
    assert_eq!(rejected.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&real_file).unwrap(), "在GitHub上\n");

    // 遍历父目录时必须跳过 junction，不修改目标文件
    let walked = Command::new(cli_bin())
        .args(["--in-place", "--no-config"])
        .arg(&walk_root)
        .output()
        .expect("run --in-place on walk_root");
    assert_eq!(walked.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&walked.stderr).contains("跳过符号链接/重解析点"));
    assert_eq!(fs::read_to_string(&real_file).unwrap(), "在GitHub上\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn config_preset_conversion_priority_chain_and_errors() {
    let dir = unique_dir("config-priority");
    let cfg_path = dir.join("project-rules.yaml");
    let bad_cfg_path = dir.join("broken.yaml");
    let doc_path = dir.join("sample.md");

    fs::write(
        &cfg_path,
        r#"enabled:
  - spacing.cjk-latin
replacements:
  - from: "FooCorp"
    to: "富科"
    active: true
conversion: none
user_presets:
  - name: "TWDocs"
    enabled:
      - spacing.cjk-latin
      - spacing.cjk-number
    replacements:
      - from: "v(\\d+)"
        to: "版本 $1"
        active: true
        is_regex: true
    conversion: s2twp
"#,
    )
    .unwrap();
    fs::write(&bad_cfg_path, "enabled: [unclosed\n").unwrap();
    fs::write(&doc_path, "在FooCorp使用v2软件，花了5000元\n").unwrap();

    // 1) --config 生效：继承规则与自定义替换
    let from_cfg = Command::new(cli_bin())
        .args(["--config"])
        .arg(&cfg_path)
        .arg(&doc_path)
        .output()
        .expect("run with --config");
    assert_eq!(from_cfg.status.code(), Some(0));
    let from_cfg_out = String::from_utf8_lossy(&from_cfg.stdout);
    assert!(from_cfg_out.contains("富科"), "stdout: {from_cfg_out}");
    assert!(
        from_cfg_out.contains("花了5000元"),
        "only spacing.cjk-latin enabled in config: {from_cfg_out}"
    );

    // 2) --preset 完整展开用户预设（覆盖 --config 的规则、替换与转换）
    let from_preset = Command::new(cli_bin())
        .args(["--config"])
        .arg(&cfg_path)
        .args(["--preset", "TWDocs"])
        .arg(&doc_path)
        .output()
        .expect("run with --config --preset");
    assert_eq!(from_preset.status.code(), Some(0));
    let from_preset_out = String::from_utf8_lossy(&from_preset.stdout);
    assert!(
        from_preset_out.contains("版本 2"),
        "preset regex replacement should apply: {from_preset_out}"
    );
    assert!(
        from_preset_out.contains("花了 5000 元"),
        "preset spacing.cjk-number should apply: {from_preset_out}"
    );
    if cfg!(feature = "simplified-trad-conversion") {
        assert!(
            from_preset_out.contains("軟體"),
            "preset s2twp should convert 软件 -> 軟體: {from_preset_out}"
        );
    }

    // 3) 显式 --conversion none 覆盖 --preset 中的 s2twp，显式 --rules none 覆盖规则
    let overridden = Command::new(cli_bin())
        .args(["--config"])
        .arg(&cfg_path)
        .args([
            "--preset",
            "TWDocs",
            "--rules",
            "none",
            "--conversion",
            "none",
        ])
        .arg(&doc_path)
        .output()
        .expect("run with explicit overrides");
    assert_eq!(overridden.status.code(), Some(0));
    let overridden_out = String::from_utf8_lossy(&overridden.stdout);
    assert!(
        overridden_out.contains("版本 2软件，花了5000元"),
        "expected preset replacement + no rules + no conversion, got: {overridden_out}"
    );

    // 4) --config 缺失或非法 YAML 直接退出码 2
    let missing_cfg = Command::new(cli_bin())
        .args(["--config"])
        .arg(dir.join("missing.yaml"))
        .arg(&doc_path)
        .output()
        .expect("run with missing --config");
    assert_eq!(missing_cfg.status.code(), Some(2));

    let broken_cfg = Command::new(cli_bin())
        .args(["--config"])
        .arg(&bad_cfg_path)
        .arg(&doc_path)
        .output()
        .expect("run with broken --config");
    assert_eq!(broken_cfg.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn explicit_conversion_behavior_matches_feature_capability() {
    let mut child = Command::new(cli_bin())
        .args(["--stdin", "--conversion", "s2twp", "--no-config"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn --conversion s2twp");
    write_stdin_allow_broken_pipe(&mut child, "使用软件");
    let out = child.wait_with_output().unwrap();
    if cfg!(feature = "simplified-trad-conversion") {
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "使用軟體");
    } else {
        assert_eq!(out.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("simplified-trad-conversion"),
            "stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn list_rules_and_list_presets_and_mutual_exclusion_exit_codes() {
    let dir = unique_dir("list-and-conflicts");
    let cfg_path = dir.join("rules.yaml");
    fs::write(
        &cfg_path,
        r#"user_presets:
  - name: "CustomTeam"
    enabled:
      - spacing.cjk-latin
    replacements: []
    conversion: none
"#,
    )
    .unwrap();

    // --list-rules=json 退出 0 并返回合法数组
    let rules_json = Command::new(cli_bin())
        .args(["--list-rules=json"])
        .output()
        .expect("run --list-rules=json");
    assert_eq!(rules_json.status.code(), Some(0));
    let parsed_rules: serde_json::Value =
        serde_json::from_slice(&rules_json.stdout).expect("valid rules json");
    assert!(parsed_rules
        .as_array()
        .is_some_and(|arr| arr.iter().any(|r| r["key"] == "spacing.cjk-latin")));

    // --list-presets=json --config 包含内置与自定义预设
    let presets_with_cfg = Command::new(cli_bin())
        .args(["--list-presets=json", "--config"])
        .arg(&cfg_path)
        .output()
        .expect("run --list-presets=json --config");
    assert_eq!(presets_with_cfg.status.code(), Some(0));
    let parsed_presets: serde_json::Value =
        serde_json::from_slice(&presets_with_cfg.stdout).expect("valid presets json");
    let arr = parsed_presets.as_array().unwrap();
    assert!(arr
        .iter()
        .any(|p| p["source"] == "builtin" && p["key"] == "copywriting"));
    assert!(arr
        .iter()
        .any(|p| p["source"] == "user" && p["key"] == "CustomTeam"));

    // --list-presets=text --no-config 不含自定义预设
    let presets_no_cfg = Command::new(cli_bin())
        .args(["--list-presets=text", "--no-config"])
        .output()
        .expect("run --list-presets=text --no-config");
    assert_eq!(presets_no_cfg.status.code(), Some(0));
    let presets_text = String::from_utf8_lossy(&presets_no_cfg.stdout);
    assert!(presets_text.contains("copywriting"));
    assert!(!presets_text.contains("CustomTeam"));

    // 互斥参数全部返回退出码 2
    for conflict_args in [
        vec!["--config", "a.yaml", "--no-config", "--stdin"],
        vec!["--list-rules", "--stdin"],
        vec!["--list-presets", "--clipboard"],
        vec!["--list-rules", "--list-presets"],
        vec!["--clipboard", "--stdin"],
        vec!["--clipboard", "--in-place"],
        vec!["--clipboard", "--output", "out.md"],
        vec!["--clipboard", "article.md"],
    ] {
        let out = Command::new(cli_bin())
            .args(&conflict_args)
            .output()
            .expect("run conflicting cli args");
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {conflict_args:?}, stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn config_rejects_symlink_with_exit_code_2() {
    use std::os::unix::fs::symlink;

    let dir = unique_dir("config-symlink");
    let real_cfg = dir.join("real.yaml");
    let link_cfg = dir.join("link.yaml");
    let doc = dir.join("doc.md");
    fs::write(&real_cfg, "enabled: []\n").unwrap();
    fs::write(&doc, "在GitHub上\n").unwrap();
    symlink(&real_cfg, &link_cfg).unwrap();

    let out = Command::new(cli_bin())
        .args(["--config"])
        .arg(&link_cfg)
        .arg(&doc)
        .output()
        .expect("run --config symlink");
    assert_eq!(out.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn config_rejects_windows_junction_parent_with_exit_code_2() {
    let dir = unique_dir("config-win-junction");
    let real_dir = dir.join("real_cfg_dir");
    fs::create_dir_all(&real_dir).unwrap();
    let real_cfg = real_dir.join("rules.yaml");
    let doc = dir.join("doc.md");
    fs::write(&real_cfg, "enabled: []\n").unwrap();
    fs::write(&doc, "在GitHub上\n").unwrap();

    let junction_dir = dir.join("linked_cfg_dir");
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction_dir)
        .arg(&real_dir)
        .status()
        .expect("create NTFS junction");
    assert!(status.success());

    let out = Command::new(cli_bin())
        .args(["--config"])
        .arg(junction_dir.join("rules.yaml"))
        .arg(&doc)
        .output()
        .expect("run --config via junction");
    assert_eq!(out.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn standalone_cli_no_args_prints_usage_and_flags_without_input_exit_2() {
    let no_args = Command::new(cli_bin())
        .output()
        .expect("run copypolish with no args");
    assert_eq!(no_args.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&no_args.stdout);
    assert!(stdout.contains("用法：copypolish"), "stdout: {stdout}");

    let missing_input = Command::new(cli_bin())
        .args(["--no-config"])
        .output()
        .expect("run copypolish --no-config without input");
    assert_eq!(missing_input.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&missing_input.stderr);
    assert!(stderr.contains("copypolish-tui"), "stderr: {stderr}");
}

#[cfg(feature = "tui")]
#[test]
fn copypolish_tui_non_interactive_cli_remains_100_percent_compatible() {
    let tui_bin = env!("CARGO_BIN_EXE_copypolish-tui");

    // 1) --list-rules=json 输出完全一致
    let cli_rules = Command::new(cli_bin())
        .args(["--list-rules=json"])
        .output()
        .expect("copypolish --list-rules=json");
    let tui_rules = Command::new(tui_bin)
        .args(["--list-rules=json"])
        .output()
        .expect("copypolish-tui --list-rules=json");
    assert_eq!(cli_rules.status.code(), Some(0));
    assert_eq!(tui_rules.status.code(), Some(0));
    assert_eq!(cli_rules.stdout, tui_rules.stdout);

    // 2) --stdin --no-config 输出完全一致
    let mut child_cli = Command::new(cli_bin())
        .args(["--stdin", "--no-config"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn copypolish");
    write_stdin_allow_broken_pipe(&mut child_cli, "在GitHub上，花了5000元");
    let out_cli = child_cli.wait_with_output().unwrap();

    let mut child_tui = Command::new(tui_bin)
        .args(["--stdin", "--no-config"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn copypolish-tui");
    write_stdin_allow_broken_pipe(&mut child_tui, "在GitHub上，花了5000元");
    let out_tui = child_tui.wait_with_output().unwrap();

    assert_eq!(out_cli.status.code(), Some(0));
    assert_eq!(out_tui.status.code(), Some(0));
    assert_eq!(out_cli.stdout, out_tui.stdout);
}

#[test]
fn cli_directory_scan_supports_include_exclude_typ_and_windows_separators() {
    let dir = unique_dir("glob-filter");
    fs::create_dir_all(dir.join("docs").join("drafts")).unwrap();
    fs::create_dir_all(dir.join("archive").join("2025")).unwrap();

    fs::write(dir.join("docs").join("keep.md"), "在GitHub上\n").unwrap();
    fs::write(dir.join("docs").join("skip.generated.md"), "在GitHub上\n").unwrap();
    fs::write(
        dir.join("docs").join("drafts").join("wip.md"),
        "在GitHub上\n",
    )
    .unwrap();
    fs::write(
        dir.join("archive").join("2025").join("old.md"),
        "在GitHub上\n",
    )
    .unwrap();
    fs::write(
        dir.join("docs").join("math.typ"),
        "公式$ a + b = c $和5000元\n",
    )
    .unwrap();

    // 1) --exclude 支持 archive/**、*.generated.md 与 Windows 反斜杠路径 docs\drafts\*.md
    let out = Command::new(cli_bin())
        .args([
            "--check",
            "--stats=json",
            "--no-config",
            "--exclude",
            "archive/**",
            "--exclude=*.generated.md",
            "--exclude",
            r"docs\drafts\*.md",
        ])
        .arg(&dir)
        .output()
        .expect("run copypolish with --exclude");
    assert_eq!(out.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        parsed["filesChecked"], 2,
        "only keep.md and math.typ: {parsed}"
    );
    assert_eq!(parsed["filesChanged"], 2);

    // 2) --include 仅保留 *.typ，同时仍受 --exclude 约束
    let out_inc = Command::new(cli_bin())
        .args([
            "--check",
            "--stats=json",
            "--no-config",
            "--include",
            "**/*.typ",
            "--exclude",
            "archive/**",
        ])
        .arg(&dir)
        .output()
        .expect("run copypolish with --include");
    assert_eq!(out_inc.status.code(), Some(1));
    let parsed_inc: serde_json::Value = serde_json::from_slice(&out_inc.stdout).unwrap();
    assert_eq!(parsed_inc["filesChecked"], 1, "only math.typ: {parsed_inc}");

    // 3) 非法 glob 返回退出码 2
    let bad_glob = Command::new(cli_bin())
        .args(["--check", "--no-config", "--exclude", "[unclosed"])
        .arg(&dir)
        .output()
        .expect("run copypolish with invalid glob");
    assert_eq!(bad_glob.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_directory_scan_respects_layered_gitignore_copypolishignore_negation_and_no_ignore() {
    let dir = unique_dir("ignore-files");
    fs::create_dir_all(dir.join("ignored_dir")).unwrap();
    fs::create_dir_all(dir.join("sub")).unwrap();

    // 根 .gitignore 忽略 *.txt、ignored_dir/、sub/secret.md
    fs::write(
        dir.join(".gitignore"),
        "# comment\n*.txt\nignored_dir/\nsub/secret.md\n",
    )
    .unwrap();
    // 同层 .copypolishignore 优先级高于 .gitignore：反选 keep.txt，同时额外忽略 draft.md
    fs::write(dir.join(".copypolishignore"), "!keep.txt\ndraft.md\n").unwrap();
    // 子目录 .copypolishignore 忽略 local.md
    fs::write(dir.join("sub").join(".copypolishignore"), "local.md\n").unwrap();

    fs::write(dir.join("a.md"), "在GitHub上\n").unwrap();
    fs::write(dir.join("draft.md"), "在GitHub上\n").unwrap();
    fs::write(dir.join("skip.txt"), "在GitHub上\n").unwrap();
    fs::write(dir.join("keep.txt"), "在GitHub上\n").unwrap();
    fs::write(dir.join("ignored_dir").join("inside.md"), "在GitHub上\n").unwrap();
    fs::write(dir.join("sub").join("secret.md"), "在GitHub上\n").unwrap();
    fs::write(dir.join("sub").join("local.md"), "在GitHub上\n").unwrap();
    fs::write(dir.join("sub").join("ok.md"), "在GitHub上\n").unwrap();

    // 1) 默认启用 ignore：仅扫描 a.md、keep.txt、sub/ok.md（3 个文件）
    let out = Command::new(cli_bin())
        .args(["--check", "--stats=json", "--no-config"])
        .arg(&dir)
        .output()
        .expect("run copypolish with ignore files");
    assert_eq!(out.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["filesChecked"], 3, "expected 3 files: {parsed}");

    // 2) --no-ignore 关闭忽略文件后，全部 8 个文件均被扫描
    let out_no_ignore = Command::new(cli_bin())
        .args(["--check", "--stats=json", "--no-config", "--no-ignore"])
        .arg(&dir)
        .output()
        .expect("run copypolish with --no-ignore");
    assert_eq!(out_no_ignore.status.code(), Some(1));
    let parsed_all: serde_json::Value = serde_json::from_slice(&out_no_ignore.stdout).unwrap();
    assert_eq!(
        parsed_all["filesChecked"], 8,
        "expected 8 files: {parsed_all}"
    );

    // 3) 显式传入被 ignore 的单文件路径不得被静默跳过
    let explicit_file = dir.join("draft.md");
    let out_explicit = Command::new(cli_bin())
        .args(["--check", "--stats=json", "--no-config"])
        .arg(&explicit_file)
        .output()
        .expect("run copypolish on explicit ignored file");
    assert_eq!(out_explicit.status.code(), Some(1));
    let parsed_explicit: serde_json::Value = serde_json::from_slice(&out_explicit.stdout).unwrap();
    assert_eq!(parsed_explicit["filesChecked"], 1);

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn cli_rejects_symlink_gitignore_in_directory_scan() {
    use std::os::unix::fs::symlink;

    let dir = unique_dir("symlink-ignore");
    let external = dir.join("real.ignore");
    fs::write(&external, "*.md\n").unwrap();
    symlink(&external, dir.join(".gitignore")).unwrap();
    fs::write(dir.join("doc.md"), "在GitHub上\n").unwrap();

    let out = Command::new(cli_bin())
        .args(["--check", "--no-config"])
        .arg(&dir)
        .output()
        .expect("run copypolish with symlink .gitignore");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("符号链接"));

    let _ = fs::remove_dir_all(&dir);
}
