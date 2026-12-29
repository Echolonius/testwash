#!/usr/bin/env python3
"""Offline unit tests for scripts/gen_report_preview.py (stdlib unittest)."""

from __future__ import annotations

import importlib.util
import unittest
from pathlib import Path

SCRIPT_PATH = Path(__file__).resolve().parent / "gen_report_preview.py"
SPEC = importlib.util.spec_from_file_location("gen_report_preview", SCRIPT_PATH)
assert SPEC and SPEC.loader
MOD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MOD)


class GenReportPreviewTests(unittest.TestCase):
    def test_wrap_lines_handles_empty_whitespace_and_truncation(self) -> None:
        self.assertEqual(MOD.wrap_lines("", 20), [""])
        self.assertEqual(MOD.wrap_lines("   \n\t  ", 20), [""])
        wrapped = MOD.wrap_lines("alpha beta gamma delta epsilon zeta", 12, max_lines=2)
        self.assertEqual(len(wrapped), 2)
        self.assertTrue(wrapped[-1].endswith("…"))

    def test_render_svg_clean_and_escapes_xml(self) -> None:
        data = {
            "version": "0.21.0",
            "summary": {"files_scanned": 2, "total": 0, "errors": 0, "warnings": 0},
            "findings": [],
        }
        svg = MOD.render_svg(data)
        self.assertIn("<svg", svg)
        self.assertIn("CLEAN", svg)
        self.assertIn("v0.21.0", svg)

        xss_data = {
            "version": "0.21.0",
            "summary": {"files_scanned": 1, "total": 1, "errors": 1, "warnings": 0},
            "findings": [
                {
                    "rule_id": "rust/added-ignore",
                    "severity": "error",
                    "file": "tests/<evil>&.rs",
                    "line": 7,
                    "message": "Added <script> & \"quote\"",
                    "evidence": "#[ignore] // <a>&\"b\"",
                }
            ],
        }
        svg_err = MOD.render_svg(xss_data)
        self.assertIn("ERRORS FOUND", svg_err)
        self.assertNotIn("<script>", svg_err)
        self.assertIn("&lt;script&gt;", svg_err)
        self.assertIn("&amp;", svg_err)

    def test_render_svg_warning_badge(self) -> None:
        data = {
            "version": "0.21.0",
            "summary": {"files_scanned": 1, "total": 1, "errors": 0, "warnings": 1},
            "findings": [
                {
                    "rule_id": "ci/workflow-weakened",
                    "severity": "warning",
                    "file": ".github/workflows/ci.yml",
                    "line": 12,
                    "message": "Weakened CI",
                    "evidence": "continue-on-error: true",
                }
            ],
        }
        svg = MOD.render_svg(data)
        self.assertIn("WARNINGS FOUND", svg)


if __name__ == "__main__":
    unittest.main()
