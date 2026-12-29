# Drop-in Chromium / Gerrit-style PRESUBMIT.py hook for testwash.
# Zero external dependencies (Python 3 stdlib only).
#
# Requires `testwash` on PATH. Uses `git diff --cached` on commit or
# `git diff origin/main...HEAD` on upload.

import json
import shutil
import subprocess

PRESUBMIT_VERSION = "2.0.0"


def _run_testwash(input_api, output_api, git_args):
    testwash = shutil.which("testwash")
    if not testwash:
        return [
            output_api.PresubmitPromptWarning(
                "testwash is not installed on PATH; skipping test-weakening check."
            )
        ]

    diff_proc = subprocess.run(
        ["git", "diff", "--unified=3", *git_args],
        cwd=input_api.PresubmitLocalPath(),
        capture_output=True,
        text=True,
        check=False,
    )
    if diff_proc.returncode != 0 or not diff_proc.stdout.strip():
        return []

    tw_proc = subprocess.run(
        [testwash, "--format", "json", "--fail-on", "error", "--fail-on-truncated"],
        input=diff_proc.stdout,
        cwd=input_api.PresubmitLocalPath(),
        capture_output=True,
        text=True,
        check=False,
    )

    try:
        report = json.loads(tw_proc.stdout)
    except json.JSONDecodeError:
        if tw_proc.returncode != 0:
            return [
                output_api.PresubmitError(
                    f"testwash failed (exit {tw_proc.returncode}): {tw_proc.stderr.strip()}"
                )
            ]
        return []

    errors = []
    warnings = []
    for f in report.get("findings", []):
        msg = f"{f.get('file')}:{f.get('line')} [{f.get('rule_id')}] {f.get('message')}"
        if f.get("severity") == "error":
            errors.append(msg)
        else:
            warnings.append(msg)

    results = []
    if errors:
        results.append(
            output_api.PresubmitError("testwash found blocking test weakenings:", items=errors)
        )
    if warnings:
        results.append(
            output_api.PresubmitPromptWarning("testwash warnings (review before submitting):", items=warnings)
        )
    return results


def CheckChangeOnCommit(input_api, output_api):
    return _run_testwash(input_api, output_api, ["--cached"])


def CheckChangeOnUpload(input_api, output_api):
    return _run_testwash(input_api, output_api, ["origin/main...HEAD"])
