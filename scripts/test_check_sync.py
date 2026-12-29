#!/usr/bin/env python3
"""Offline unit tests for scripts/check_sync.py drift detection (stdlib unittest)."""

from __future__ import annotations

import importlib.util
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT_PATH = Path(__file__).resolve().parent / "check_sync.py"
SPEC = importlib.util.spec_from_file_location("check_sync", SCRIPT_PATH)
assert SPEC and SPEC.loader
MOD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MOD)


class CheckSyncTests(unittest.TestCase):
    def test_extract_cargo_version_matches_repo(self) -> None:
        ver = MOD.extract_cargo_version()
        self.assertRegex(ver, r"^\d+\.\d+\.\d+$")

    def test_current_repo_passes_sync_check(self) -> None:
        self.assertEqual(MOD.main(), 0)

    def test_detects_version_drift_in_server_json(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            real_root = MOD.REPO_ROOT
            for rel in (
                "Cargo.toml",
                "server.json",
                "wrappers/npm/package.json",
                "wrappers/pypi/pyproject.toml",
                "wrappers/pypi/testwash_cli.py",
                "Formula/testwash.rb",
                "README.md",
                "CHANGELOG.md",
                "benchmarks/manifest.json",
                "benchmarks/README.md",
                "docs/STATUS.md",
                "docs/I18N.md",
                "AGENTS.md",
                "ROADMAP.md",
                "TRANSPARENCY.md",
                "docs/index.html",
            ):
                src = real_root / rel
                if src.exists():
                    dst = root / rel
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(src, dst)
            shutil.copytree(real_root / "src", root / "src")
            (root / "server.json").write_text(
                (root / "server.json").read_text(encoding="utf-8").replace(
                    MOD.extract_cargo_version(), "0.0.1", 1
                ),
                encoding="utf-8",
            )
            with mock.patch.object(MOD, "REPO_ROOT", root):
                rc = MOD.main()
            self.assertNotEqual(rc, 0)


if __name__ == "__main__":
    unittest.main()
