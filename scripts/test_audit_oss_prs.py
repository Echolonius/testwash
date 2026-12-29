import contextlib
import io
import json
import pathlib
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import audit_oss_prs as audit


def result(stdout="", stderr="", returncode=0):
    return subprocess.CompletedProcess(args=[], returncode=returncode, stdout=stdout, stderr=stderr)


class AuditRepoTests(unittest.TestCase):
    def test_list_error(self):
        for stderr, expected in [
            ("temporary error\n", "temporary error"),
            ("", "gh pr list exited 1"),
        ]:
            with self.subTest(stderr=stderr), patch.object(
                audit, "run_gh", return_value=result(stderr=stderr, returncode=1)
            ), patch.object(audit.subprocess, "run") as scan:
                summary = audit.audit_repo("owner/repo", 5, "testwash", [])
                self.assertEqual(summary, {
                    "repo": "owner/repo", "error": expected, "evaluated": 0,
                    "clean": 0, "flagged": [], "skipped": 0, "rule_counts": {},
                })
                scan.assert_not_called()

    def test_skipped_diffs_and_sorted_rule_counts(self):
        prs = [{"number": n, "title": f"PR {n}"} for n in range(1, 6)]
        flagged_report = {
            "findings": [{"rule_id": "Z"}, {"rule_id": "A"}, {"rule_id": "Z"}],
            "summary": {"files_scanned": 2},
        }
        gh_results = [
            result(json.dumps(prs)),
            result(returncode=1), result(" "), result("diff 3"),
            result("diff 4"), result("diff 5"),
        ]
        scan_results = [
            result("not json"),
            result(json.dumps(flagged_report)),
            result(json.dumps({"findings": []})),
        ]
        with patch.object(audit, "run_gh", side_effect=gh_results), patch.object(
            audit.subprocess, "run", side_effect=scan_results
        ) as scan, contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            summary = audit.audit_repo("owner/repo", 5, "testwash", [])
        self.assertEqual(scan.call_count, 3)
        self.assertEqual(summary["evaluated"], 2)
        self.assertEqual(summary["clean"], 1)
        self.assertEqual(summary["skipped"], 3)
        self.assertEqual(summary["flagged"], [
            {"pr": 4, "title": "PR 4", "files_scanned": 2,
             "findings": 3, "rules": ["A", "Z"]},
        ])
        self.assertEqual(list(summary["rule_counts"].items()), [("A", 1), ("Z", 2)])

    def test_main_writes_json_summary(self):
        reports = [
            {"repo": "a/one", "evaluated": 2, "clean": 1, "skipped": 0,
             "flagged": [{"pr": 1}], "rule_counts": {"Z": 2}},
            {"repo": "b/two", "evaluated": 1, "clean": 0, "skipped": 1,
             "flagged": [{"pr": 2}], "rule_counts": {"A": 1, "Z": 1}},
        ]
        with tempfile.TemporaryDirectory() as directory:
            output = pathlib.Path(directory) / "summary.json"
            args = ["audit_oss_prs.py", "--repos", "a/one,b/two", "--limit", "3",
                    "--bin", "testwash", "--profile", "strict", "--json-out", str(output)]
            with patch.object(audit.sys, "argv", args), patch.object(
                audit, "audit_repo", side_effect=reports
            ) as audit_repo, contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(audit.main(), 0)
            raw = output.read_text(encoding="utf-8")
            self.assertTrue(raw.endswith("\n"))
            payload = json.loads(raw)
            self.assertEqual(payload, {
                "total_evaluated": 3, "total_clean": 1, "clean_rate": 33.33,
                "rule_counts": {"A": 1, "Z": 3}, "repos": reports,
            })
            self.assertEqual(list(payload["rule_counts"]), ["A", "Z"])
            audit_repo.assert_any_call("a/one", 3, "testwash", ["--profile", "strict"])
            audit_repo.assert_any_call("b/two", 3, "testwash", ["--profile", "strict"])


if __name__ == "__main__":
    unittest.main()
