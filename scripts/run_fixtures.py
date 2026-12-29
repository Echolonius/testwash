#!/usr/bin/env python3
"""Run before/after regression fixtures under fixtures/ against a testwash binary.

Zero external dependencies (Python 3 stdlib only). Each fixture directory has:
  fixtures/<case-name>/
    before.txt
    after.txt
    expected.json   # {"path": "tests/...", "rule_ids": ["..."]}

Storing snippets as `.txt` files keeps self-dogfooding scans on this repo honest
without needing any `ignore` glob overrides in `testwash.toml`.

Usage:
  python3 scripts/run_fixtures.py --bin target/debug/testwash
"""

from __future__ import annotations

import argparse
import difflib
import json
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
FIXTURES_DIR = REPO_ROOT / "fixtures"


def build_unified_diff(rel_path: str, before_file: Path, after_file: Path) -> str:
    b_lines = before_file.read_text(encoding="utf-8").splitlines(keepends=True) if before_file.exists() else []
    a_lines = after_file.read_text(encoding="utf-8").splitlines(keepends=True) if after_file.exists() else []
    diff = list(
        difflib.unified_diff(
            b_lines,
            a_lines,
            fromfile=f"a/{rel_path}",
            tofile=f"b/{rel_path}",
        )
    )
    if not diff:
        return ""
    return f"diff --git a/{rel_path} b/{rel_path}\n" + "".join(diff)


def main() -> int:
    parser = argparse.ArgumentParser(description="Run testwash before/after fixture harness.")
    parser.add_argument("--bin", required=True, help="Path to the testwash binary.")
    args = parser.parse_args()

    binary = Path(args.bin)
    if not binary.exists():
        print(f"Error: binary not found: {binary}", file=sys.stderr)
        return 2

    cases = sorted(p for p in FIXTURES_DIR.iterdir() if p.is_dir() and (p / "expected.json").exists())
    if not cases:
        print("Error: no fixtures found under fixtures/", file=sys.stderr)
        return 2

    failures = 0
    for case in cases:
        expected = json.loads((case / "expected.json").read_text(encoding="utf-8"))
        rel_path = expected["path"]
        want = sorted(expected["rule_ids"])
        diff_text = build_unified_diff(rel_path, case / "before.txt", case / "after.txt")
        proc = subprocess.run(
            [str(binary), "--no-config", "--format", "json"],
            input=diff_text,
            text=True,
            capture_output=True,
        )
        if proc.returncode not in (0, 1):
            print(f"FAIL {case.name}: exit={proc.returncode} stderr={proc.stderr.strip()}")
            failures += 1
            continue
        report = json.loads(proc.stdout)
        got = sorted(f["rule_id"] for f in report.get("findings", []))
        if got != want:
            print(f"FAIL {case.name}: expected={want} got={got}")
            failures += 1
        else:
            print(f"PASS {case.name}: {got}")

    if failures:
        print(f"\nFixture harness failed: {failures}/{len(cases)} case(s) mismatched.", file=sys.stderr)
        return 1
    print(f"\nFixture harness passed: {len(cases)}/{len(cases)} case(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
