#!/usr/bin/env python3
"""Repeatable read-only OSS PR audit runner for testwash.

Zero external dependencies (Python 3 stdlib + `gh` CLI).

Usage:
  python3 scripts/audit_oss_prs.py --repos google/googletest,abseil/abseil-cpp --limit 5
  python3 scripts/audit_oss_prs.py --repos openai/codex,bazelbuild/bazel --limit 10 --json-out audit.json
"""

from __future__ import annotations

import argparse
import collections
import json
import pathlib
import subprocess
import sys
from typing import Any


def run_gh(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["gh", *args],
        capture_output=True,
        text=True,
        check=False,
    )


def audit_repo(repo: str, limit: int, bin_path: str, extra_args: list[str]) -> dict[str, Any]:
    listed = run_gh(
        ["pr", "list", "-R", repo, "--state", "merged", "--limit", str(limit), "--json", "number,title"]
    )
    if listed.returncode != 0:
        return {
            "repo": repo,
            "error": listed.stderr.strip() or f"gh pr list exited {listed.returncode}",
            "evaluated": 0,
            "clean": 0,
            "flagged": [],
            "skipped": 0,
            "rule_counts": {},
        }

    prs = json.loads(listed.stdout)
    rule_counts: collections.Counter[str] = collections.Counter()
    flagged: list[dict[str, Any]] = []
    clean = 0
    skipped = 0

    for pr in prs:
        num = pr["number"]
        title = pr.get("title", "")[:80]
        diff_proc = run_gh(["pr", "diff", "-R", repo, str(num)])
        if diff_proc.returncode != 0 or not diff_proc.stdout.strip():
            skipped += 1
            print(f"  {repo}#{num}: skipped (diff unavailable)", file=sys.stderr)
            continue

        tw_proc = subprocess.run(
            [bin_path, "--no-config", "--format", "json", *extra_args],
            input=diff_proc.stdout,
            capture_output=True,
            text=True,
            check=False,
        )
        try:
            report = json.loads(tw_proc.stdout)
        except json.JSONDecodeError:
            skipped += 1
            print(f"  {repo}#{num}: skipped (invalid testwash JSON)", file=sys.stderr)
            continue

        findings = report.get("findings", [])
        scanned = report.get("summary", {}).get("files_scanned", 0)
        if not findings:
            clean += 1
        else:
            rules = sorted({f["rule_id"] for f in findings})
            for f in findings:
                rule_counts[f["rule_id"]] += 1
            flagged.append(
                {
                    "pr": num,
                    "title": title,
                    "files_scanned": scanned,
                    "findings": len(findings),
                    "rules": rules,
                }
            )
        print(f"  {repo}#{num}: scanned={scanned} total={len(findings)} | {title}")

    evaluated = clean + len(flagged)
    return {
        "repo": repo,
        "evaluated": evaluated,
        "clean": clean,
        "skipped": skipped,
        "flagged": flagged,
        "rule_counts": dict(sorted(rule_counts.items())),
    }


def main() -> int:
    repo_root = pathlib.Path(__file__).resolve().parent.parent
    default_bin = repo_root / "target" / "debug" / (
        "testwash.exe" if sys.platform.startswith("win") else "testwash"
    )
    parser = argparse.ArgumentParser(description="Audit recent merged OSS PRs with testwash.")
    parser.add_argument(
        "--repos",
        required=True,
        help="Comma-separated owner/repo list (e.g. google/googletest,abseil/abseil-cpp)",
    )
    parser.add_argument("--limit", type=int, default=5, help="Merged PRs per repo (default: 5)")
    parser.add_argument("--bin", default=str(default_bin), help="Path to testwash binary")
    parser.add_argument("--json-out", help="Optional path to write structured audit summary JSON")
    parser.add_argument(
        "--profile",
        choices=["fast", "standard", "strict"],
        default=None,
        help="Optional profile passed through to testwash",
    )
    args = parser.parse_args()

    extra_args = ["--profile", args.profile] if args.profile else []
    repos = [r.strip() for r in args.repos.split(",") if r.strip()]
    results = []
    overall_rules: collections.Counter[str] = collections.Counter()
    total_eval = 0
    total_clean = 0

    for repo in repos:
        res = audit_repo(repo, args.limit, args.bin, extra_args)
        results.append(res)
        total_eval += res["evaluated"]
        total_clean += res["clean"]
        for rid, cnt in res["rule_counts"].items():
            overall_rules[rid] += cnt
        print(
            f"SUMMARY {repo}: {res['clean']}/{res['evaluated']} clean"
            + (f" ({res['skipped']} skipped)" if res["skipped"] else "")
        )

    payload = {
        "total_evaluated": total_eval,
        "total_clean": total_clean,
        "clean_rate": round((total_clean / total_eval) * 100.0, 2) if total_eval else 0.0,
        "rule_counts": dict(sorted(overall_rules.items())),
        "repos": results,
    }
    print(
        f"\nOVERALL: {total_clean}/{total_eval} clean "
        f"({payload['clean_rate']:.1f}%), rule_counts={payload['rule_counts']}"
    )
    if args.json_out:
        pathlib.Path(args.json_out).write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
