"""scripts/verify.py 中 E2E 审计策略期限校验与 e2e-wdio 编译覆盖的单元测试。

运行方式：

    python3 -m unittest discover -s tests -v
"""

from __future__ import annotations

from datetime import date
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO_ROOT / "scripts"))

import verify  # noqa: E402


def write_policy(tmp_dir: str, payload: object) -> Path:
    path = Path(tmp_dir) / "e2e-audit-policy.json"
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")
    return path


class E2eAuditPolicyValidationTest(unittest.TestCase):
    def test_valid_and_boundary_review_after_pass(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            policy_path = write_policy(
                tmp,
                {
                    "schema_version": 1,
                    "accepted_advisories": [
                        {"id": "GHSA-aaaa-bbbb-cccc", "review_after": "2027-03-31"},
                        {"id": "GHSA-dddd-eeee-ffff", "review_after": "2026-12-23"},
                    ],
                },
            )
            loaded = verify.load_e2e_audit_policy(
                policy_path=policy_path,
                today=date(2026, 12, 23),
            )
        self.assertEqual(set(loaded.keys()), {"GHSA-aaaa-bbbb-cccc", "GHSA-dddd-eeee-ffff"})

    def test_empty_accepted_advisories_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            policy_path = write_policy(
                tmp,
                {"schema_version": 1, "accepted_advisories": []},
            )
            loaded = verify.load_e2e_audit_policy(
                policy_path=policy_path,
                today=date(2026, 12, 23),
            )
        self.assertEqual(loaded, {})

    def test_missing_review_after_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            policy_path = write_policy(
                tmp,
                {
                    "schema_version": 1,
                    "accepted_advisories": [
                        {"id": "GHSA-missing-date"},
                    ],
                },
            )
            with self.assertRaises(subprocess.CalledProcessError):
                verify.load_e2e_audit_policy(
                    policy_path=policy_path,
                    today=date(2026, 12, 23),
                )

    def test_invalid_review_after_format_fails(self) -> None:
        for bad_value in ("2027/03/31", "2027-3-31", "soon", None, 20270331):
            with self.subTest(review_after=bad_value):
                with tempfile.TemporaryDirectory() as tmp:
                    policy_path = write_policy(
                        tmp,
                        {
                            "schema_version": 1,
                            "accepted_advisories": [
                                {"id": "GHSA-bad-format", "review_after": bad_value},
                            ],
                        },
                    )
                    with self.assertRaises(subprocess.CalledProcessError):
                        verify.load_e2e_audit_policy(
                            policy_path=policy_path,
                            today=date(2026, 12, 23),
                        )

    def test_expired_review_after_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            policy_path = write_policy(
                tmp,
                {
                    "schema_version": 1,
                    "accepted_advisories": [
                        {"id": "GHSA-expired-item", "review_after": "2026-12-22"},
                    ],
                },
            )
            with self.assertRaises(subprocess.CalledProcessError):
                verify.load_e2e_audit_policy(
                    policy_path=policy_path,
                    today=date(2026, 12, 23),
                )

    def test_repository_policy_is_currently_valid(self) -> None:
        loaded = verify.load_e2e_audit_policy()
        self.assertIsInstance(loaded, dict)


class RustProfileCoverageTest(unittest.TestCase):
    def test_rust_profile_includes_e2e_wdio_check(self) -> None:
        commands = verify.rust_commands()
        matched = [
            args
            for _label, args in commands
            if args[:2] == ["cargo", "check"] and "--features" in args and "e2e-wdio" in args
        ]
        self.assertEqual(len(matched), 1, f"expected one e2e-wdio cargo check command, got {commands}")

    def test_ensure_frontend_dist_creates_and_cleans_up_missing_dir(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist_dir = Path(tmp) / "frontend" / "dist"
            self.assertFalse(dist_dir.exists())
            with verify.ensure_frontend_dist_for_check(dist_dir):
                self.assertTrue(dist_dir.is_dir())
            self.assertFalse(dist_dir.exists())

    def test_ensure_frontend_dist_preserves_existing_dir(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist_dir = Path(tmp) / "frontend" / "dist"
            dist_dir.mkdir(parents=True)
            marker = dist_dir / "index.html"
            marker.write_text("<html></html>", encoding="utf-8")
            with verify.ensure_frontend_dist_for_check(dist_dir):
                self.assertTrue(marker.exists())
            self.assertTrue(marker.exists())


if __name__ == "__main__":
    unittest.main()
