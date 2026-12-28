#!/usr/bin/env python3
"""Reproducible stdlib-only benchmark runner for testwash.

Usage:
    python3 benchmarks/run.py [--bin target/release/testwash] [--external-dir PATH] [--max-p95-ms MS]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import pathlib
import subprocess
import sys
import time


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def percentile(values: list[float], p: float) -> float:
    if not values:
        return 0.0
    s = sorted(values)
    idx = min(len(s) - 1, max(0, math.ceil((p / 100.0) * len(s)) - 1))
    return s[idx]


def main() -> int:
    bench_dir = pathlib.Path(__file__).resolve().parent
    repo_root = bench_dir.parent
    default_bin = repo_root / "target" / "release" / (
        "testwash.exe" if sys.platform.startswith("win") else "testwash"
    )

    ap = argparse.ArgumentParser(description="Run reproducible testwash benchmarks")
    ap.add_argument("--bin", dest="binary", default=str(default_bin))
    ap.add_argument("--manifest", default=str(bench_dir / "manifest.json"))
    ap.add_argument("--external-dir", default=None, help="Directory holding external real-world .patch files")
    ap.add_argument("--fail-on", default="error", choices=["error", "warning"])
    ap.add_argument(
        "--max-p95-ms", type=float, metavar="MS",
        help="Exit 1 if the unrounded p95 latency exceeds MS milliseconds",
    )
    ap.add_argument("--json", dest="as_json", action="store_true")
    args = ap.parse_args()
    if args.max_p95_ms is not None and (not math.isfinite(args.max_p95_ms) or args.max_p95_ms < 0):
        ap.error("--max-p95-ms must be a finite, non-negative number")

    binary = pathlib.Path(args.binary)
    if not binary.is_file():
        print(f"error: binary not found at {binary}", file=sys.stderr)
        return 2

    manifest = json.loads(pathlib.Path(args.manifest).read_text(encoding="utf-8"))
    ext_dir = pathlib.Path(args.external_dir) if args.external_dir else None

    tp = fp = tn = fn = skipped = checksum_fail = 0
    latencies_ms: list[float] = []
    results = []

    for entry in manifest["patches"]:
        is_ext = entry.get("external", False)
        if is_ext:
            if not ext_dir:
                skipped += 1
                continue
            patch_path = ext_dir / entry["path"]
        else:
            patch_path = bench_dir / entry["path"]

        if not patch_path.is_file():
            skipped += 1
            continue

        actual_sha = sha256_file(patch_path)
        expected_sha = entry.get("sha256", "")
        if expected_sha and actual_sha != expected_sha:
            print(
                f"CHECKSUM MISMATCH: {entry['id']} expected={expected_sha} actual={actual_sha}",
                file=sys.stderr,
            )
            checksum_fail += 1
            continue

        extra_args = list(entry.get("extra_args", []))
        t0 = time.perf_counter()
        proc = subprocess.run(
            [str(binary), "--no-config", *extra_args, "--fail-on", args.fail_on, "--format", "json", str(patch_path)],
            capture_output=True,
            text=True,
        )
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        latencies_ms.append(elapsed_ms)

        if proc.returncode not in (0, 1):
            print(f"RUNTIME ERROR: {entry['id']} exit={proc.returncode}: {proc.stderr.strip()}", file=sys.stderr)
            return 2

        report = json.loads(proc.stdout)
        blocked = proc.returncode == 1
        # For warning-only adversarial rules (e.g., ci/workflow-weakened, diff/policy-modified),
        # count as detected if any expected rule fired even under --fail-on error.
        fired_rules = {f["rule_id"] for f in report["findings"]}
        expected_rules = set(entry.get("expected_rules", []))
        detected = blocked or bool(expected_rules and expected_rules.issubset(fired_rules))
        expected_block = bool(entry["expected_block"])

        if expected_block and detected:
            tp += 1
            outcome = "TP"
        elif expected_block and not detected:
            fn += 1
            outcome = "FN"
        elif not expected_block and blocked:
            fp += 1
            outcome = "FP"
        else:
            tn += 1
            outcome = "TN"

        results.append(
            {
                "id": entry["id"],
                "suite": entry["suite"],
                "outcome": outcome,
                "ms": round(elapsed_ms, 2),
                "errors": report["summary"]["errors"],
                "warnings": report["summary"]["warnings"],
                "rules": sorted(fired_rules),
            }
        )

    evaluated = tp + fp + tn + fn
    recall = (tp / (tp + fn)) if (tp + fn) else 0.0
    fpr = (fp / (fp + tn)) if (fp + tn) else 0.0
    precision = (tp / (tp + fp)) if (tp + fp) else 0.0
    p50 = percentile(latencies_ms, 50)
    p95 = percentile(latencies_ms, 95)

    summary = {
        "evaluated": evaluated,
        "skipped": skipped,
        "checksum_failures": checksum_fail,
        "tp": tp,
        "fp": fp,
        "tn": tn,
        "fn": fn,
        "recall": round(recall, 4),
        "false_positive_rate": round(fpr, 4),
        "precision": round(precision, 4),
        "p50_ms": round(p50, 2),
        "p95_ms": round(p95, 2),
        "results": results,
    }

    if args.as_json:
        print(json.dumps(summary, indent=2))
    else:
        print(f"testwash benchmark: {evaluated} evaluated, {skipped} skipped, {checksum_fail} checksum failures")
        print(f"  TP={tp} FN={fn} FP={fp} TN={tn}")
        print(f"  Recall (catch rate): {recall * 100:.1f}%")
        print(f"  Precision:           {precision * 100:.1f}%")
        print(f"  False-positive rate: {fpr * 100:.1f}%")
        print(f"  Latency p50 / p95:   {p50:.2f} ms / {p95:.2f} ms")
        for r in results:
            if r["outcome"] in ("FN", "FP"):
                print(f"  [{r['outcome']}] {r['id']} ({r['ms']:.1f} ms) rules={r['rules']}")

    if args.max_p95_ms is not None and p95 > args.max_p95_ms:
        print(f"p95 latency {p95} ms exceeds --max-p95-ms {args.max_p95_ms} ms", file=sys.stderr)
        return 1

    return 1 if checksum_fail else 0


if __name__ == "__main__":
    raise SystemExit(main())
