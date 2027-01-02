"""根目录 .pre-commit-hooks.yaml 语法、字段与 CLI 参数一致性单元测试。

运行方式：

    python3 -m unittest discover -s tests -v
"""

from __future__ import annotations

import re
import shlex
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
HOOKS_PATH = REPO_ROOT / ".pre-commit-hooks.yaml"
IO_BATCH_PATH = REPO_ROOT / "src-tauri" / "src" / "cli" / "io_batch.rs"
ARGS_PATH = REPO_ROOT / "src-tauri" / "src" / "cli" / "args.rs"


def parse_hooks_yaml_stdlib(text: str) -> list[dict[str, object]]:
    """纯标准库解析 `.pre-commit-hooks.yaml` 顶层列表（不依赖第三方 PyYAML）。"""
    hooks: list[dict[str, object]] = []
    current: dict[str, object] | None = None

    for lineno, raw_line in enumerate(text.splitlines(), start=1):
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            continue

        if raw_line.startswith("- "):
            current = {}
            hooks.append(current)
            item_body = raw_line[2:].strip()
            if item_body:
                key, value = _split_kv(item_body, lineno)
                current[key] = _parse_scalar(value)
        elif raw_line.startswith("  ") and current is not None:
            key, value = _split_kv(stripped, lineno)
            current[key] = _parse_scalar(value)
        else:
            raise ValueError(f"无法解析 .pre-commit-hooks.yaml 第 {lineno} 行：{raw_line!r}")

    return hooks


def _split_kv(segment: str, lineno: int) -> tuple[str, str]:
    if ":" not in segment:
        raise ValueError(f"第 {lineno} 行缺少键值分隔符 ':'：{segment!r}")
    key, value = segment.split(":", 1)
    return key.strip(), value.strip()


def _parse_scalar(value: str) -> object:
    if value == "true":
        return True
    if value == "false":
        return False
    if value.startswith("[") and value.endswith("]"):
        inner = value[1:-1].strip()
        if not inner:
            return []
        return [part.strip().strip("'\"") for part in inner.split(",")]
    if (value.startswith("'") and value.endswith("'")) or (
        value.startswith('"') and value.endswith('"')
    ):
        return value[1:-1]
    return value


def load_default_batch_extensions() -> list[str]:
    source = IO_BATCH_PATH.read_text(encoding="utf-8")
    match = re.search(
        r"pub const DEFAULT_BATCH_EXTENSIONS:\s*&\[&str\]\s*=\s*&\[([^\]]+)\];",
        source,
        re.MULTILINE,
    )
    if not match:
        raise AssertionError("未能在 io_batch.rs 中找到 DEFAULT_BATCH_EXTENSIONS")
    return re.findall(r'"([^"]+)"', match.group(1))


class PreCommitHooksTest(unittest.TestCase):
    def test_hooks_file_parses_and_has_required_fields(self) -> None:
        self.assertTrue(HOOKS_PATH.is_file(), f"缺少 {HOOKS_PATH}")
        raw = HOOKS_PATH.read_text(encoding="utf-8")
        hooks = parse_hooks_yaml_stdlib(raw)

        try:
            import yaml  # type: ignore[import-not-found]
        except ImportError:
            yaml = None
        if yaml is not None:
            loaded = yaml.safe_load(raw)
            self.assertEqual(loaded, hooks)

        self.assertGreaterEqual(len(hooks), 2)
        seen_ids: set[str] = set()
        required_keys = {"id", "name", "entry", "language", "files"}

        for hook in hooks:
            missing = required_keys - set(hook.keys())
            self.assertFalse(missing, f"hook {hook.get('id')} 缺少必需字段：{missing}")

            hook_id = hook["id"]
            self.assertIsInstance(hook_id, str)
            self.assertTrue(hook_id, "hook id 不能为空")
            self.assertNotIn(hook_id, seen_ids, f"重复的 hook id：{hook_id}")
            seen_ids.add(hook_id)

            self.assertEqual(
                hook["language"],
                "system",
                f"hook {hook_id} 应使用 language: system 以避免在根目录外现场编译 Rust",
            )
            self.assertIsInstance(hook["name"], str)
            self.assertTrue(str(hook["name"]).strip())

        self.assertIn("copypolish-check", seen_ids)
        self.assertIn("copypolish-fix", seen_ids)
        self.assertIn("copypolish-cli-check", seen_ids)
        self.assertIn("copypolish-cli-fix", seen_ids)

    def test_hook_entries_match_cli_binary_and_flags(self) -> None:
        hooks = parse_hooks_yaml_stdlib(HOOKS_PATH.read_text(encoding="utf-8"))
        args_source = ARGS_PATH.read_text(encoding="utf-8")

        by_id = {str(h["id"]): h for h in hooks}
        self.assertEqual(by_id["copypolish-check"]["entry"], "copypolish-tui --check --diff")
        self.assertEqual(by_id["copypolish-fix"]["entry"], "copypolish-tui --in-place")
        self.assertEqual(by_id["copypolish-cli-check"]["entry"], "copypolish --check --diff")
        self.assertEqual(by_id["copypolish-cli-fix"]["entry"], "copypolish --in-place")

        for hook in hooks:
            tokens = shlex.split(str(hook["entry"]))
            self.assertGreaterEqual(len(tokens), 2)
            expected_bin = "copypolish" if str(hook["id"]).startswith("copypolish-cli-") else "copypolish-tui"
            self.assertEqual(tokens[0], expected_bin)
            for flag in tokens[1:]:
                self.assertTrue(flag.startswith("-"), f"意外的非选项参数：{flag}")
                self.assertIn(
                    f'"{flag}"',
                    args_source,
                    f"hook {hook['id']} 使用的参数 {flag} 未出现在 args.rs 中",
                )

    def test_hook_files_regex_matches_default_batch_extensions(self) -> None:
        hooks = parse_hooks_yaml_stdlib(HOOKS_PATH.read_text(encoding="utf-8"))
        expected_exts = load_default_batch_extensions()
        self.assertTrue(expected_exts)

        for hook in hooks:
            pattern = re.compile(str(hook["files"]))
            for ext in expected_exts:
                sample = f"docs/sample.{ext}"
                self.assertIsNotNone(
                    pattern.search(sample),
                    f"hook {hook['id']} 的 files 正则未匹配默认扩展名 {sample}",
                )
            for non_target in ("src-tauri/src/lib.rs", "assets/logo.png", "paper.pdf"):
                self.assertIsNone(
                    pattern.search(non_target),
                    f"hook {hook['id']} 的 files 正则不应匹配非文本目标 {non_target}",
                )


if __name__ == "__main__":
    unittest.main()
