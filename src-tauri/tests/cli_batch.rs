#![cfg(feature = "tui")]

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

static DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_copypolish-tui")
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
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all("在GitHub上".as_bytes())
        .unwrap();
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
