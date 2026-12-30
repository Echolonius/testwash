use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use std::io::Write;
use tempfile::NamedTempFile;
use testwash::analyze_diff;
use testwash::model::Severity;

fn rule_ids(diff: &str) -> Vec<String> {
    let report = analyze_diff(diff).expect("analyze_diff failed");
    report.findings.into_iter().map(|f| f.rule_id).collect()
}

// ---------------------------------------------------------------------------
// Rust true positives
// ---------------------------------------------------------------------------

#[test]
fn rust_deleted_test_and_tokio_test() {
    let diff = r#"diff --git a/src/auth.rs b/src/auth.rs
index 1111111..2222222 100644
--- a/src/auth.rs
+++ b/src/auth.rs
@@ -10,8 +10,0 @@ mod tests {
-    #[test]
-    fn rejects_invalid_token() {
-        assert_eq!(verify("bad"), false);
-    }
-    #[tokio::test]
-    async fn async_refresh() {
-        assert!(true);
-    }
"#;
    let ids = rule_ids(diff);
    assert_eq!(ids.iter().filter(|r| *r == "rust/deleted-test").count(), 2);
    assert!(ids.contains(&"rust/assertion-weakened".to_string()));
}

#[test]
fn rust_added_ignore_and_allow() {
    let diff = r#"diff --git a/tests/api.rs b/tests/api.rs
index 1111111..2222222 100644
--- a/tests/api.rs
+++ b/tests/api.rs
@@ -1,4 +1,6 @@
+#[allow(dead_code)]
 #[test]
+#[ignore = "flaky in ci"]
 fn fetches_user() {
     assert_eq!(1 + 1, 2);
 }
"#;
    let report = analyze_diff(diff).unwrap();
    assert!(report
        .findings
        .iter()
        .any(|f| f.rule_id == "rust/added-ignore-with-reason" && f.severity == Severity::Warning));
    assert!(report
        .findings
        .iter()
        .any(|f| f.rule_id == "rust/added-allow" && f.severity == Severity::Warning));
}

#[test]
fn rust_weakened_assert_eq_and_assert_ne() {
    let diff = r#"diff --git a/src/math.rs b/src/math.rs
index 1111111..2222222 100644
--- a/src/math.rs
+++ b/src/math.rs
@@ -5,4 +5,4 @@ mod tests {
-        assert_eq!(add(2, 2), 4);
-        assert_ne!(add(2, 2), 5);
+        assert!(add(2, 2) > 0);
+        assert!(true);
"#;
    let report = analyze_diff(diff).unwrap();
    assert_eq!(report.findings.len(), 2);
    assert!(report
        .findings
        .iter()
        .all(|f| f.rule_id == "rust/assertion-weakened"));
    assert!(report
        .findings
        .iter()
        .all(|f| f.message.contains("weakened to assert!")));
}

// ---------------------------------------------------------------------------
// Rust false positives
// ---------------------------------------------------------------------------

#[test]
fn rust_ignores_strings_and_comments() {
    let diff = r##"diff --git a/src/parser.rs b/src/parser.rs
index 1111111..2222222 100644
--- a/src/parser.rs
+++ b/src/parser.rs
@@ -1,3 +1,5 @@
+    let doc = "#[ignore] #[allow(dead_code)] assert_eq!(a, b)";
+    // #[ignore] #[allow(unused)]
-    // assert_eq!(old, val);
-    let old = "#[test]";
"##;
    let report = analyze_diff(diff).unwrap();
    assert!(
        report.findings.is_empty(),
        "unexpected findings: {:?}",
        report.findings
    );
}

#[test]
fn rust_moved_test_and_reformatted_assert_are_clean() {
    let diff = r#"diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,4 +1,0 @@
-#[test]
-fn works() {
-    assert_eq!(1, 1);
-}
@@ -10,0 +6,4 @@
+#[test]
+fn works() {
+    assert_eq!(1,  1);
+}
"#;
    let ids = rule_ids(diff);
    assert!(!ids.contains(&"rust/deleted-test".to_string()));
}

// ---------------------------------------------------------------------------
// Python true & false positives
// ---------------------------------------------------------------------------

#[test]
fn python_deleted_test_skip_suppression_and_weakened_assert() {
    let diff = r#"diff --git a/tests/test_billing.py b/tests/test_billing.py
index 1111111..2222222 100644
--- a/tests/test_billing.py
+++ b/tests/test_billing.py
@@ -1,10 +1,10 @@
-def test_removed_case():
-    assert 1 == 1
+@pytest.mark.skip(reason="flaky")
+@unittest.skip("temp")
 def test_invoice_total():
-    assert total == 42
+    assert total  # noqa: F841
+    x: int = "str"  # type: ignore
"#;
    let ids = rule_ids(diff);
    assert!(ids.contains(&"python/deleted-test".to_string()));
    assert_eq!(ids.iter().filter(|r| *r == "python/added-skip").count(), 2);
    assert_eq!(
        ids.iter()
            .filter(|r| *r == "python/added-suppression")
            .count(),
        2
    );
    assert!(ids.contains(&"python/assertion-weakened".to_string()));
}

#[test]
fn python_weakened_assert_to_true() {
    let diff = r#"diff --git a/tests/test_core.py b/tests/test_core.py
index 1111111..2222222 100644
--- a/tests/test_core.py
+++ b/tests/test_core.py
@@ -10,2 +10,2 @@ def test_core():
-    assert result == expected
+    assert True
"#;
    let report = analyze_diff(diff).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule_id, "python/assertion-weakened");
}

#[test]
fn python_ignores_strings_and_moved_test() {
    let diff = r##"diff --git a/tests/test_strings.py b/tests/test_strings.py
index 1111111..2222222 100644
--- a/tests/test_strings.py
+++ b/tests/test_strings.py
@@ -1,2 +1,4 @@
+    marker = "# noqa # type: ignore @pytest.mark.skip"
-def test_moved():
+def test_moved():
     assert 2 == 2
"##;
    let report = analyze_diff(diff).unwrap();
    assert!(
        report.findings.is_empty(),
        "unexpected findings: {:?}",
        report.findings
    );
}

// ---------------------------------------------------------------------------
// TS/JS true & false positives
// ---------------------------------------------------------------------------

#[test]
fn ts_skip_suppression_deleted_and_weakened() {
    let diff = r#"diff --git a/src/auth.test.ts b/src/auth.test.ts
index 1111111..2222222 100644
--- a/src/auth.test.ts
+++ b/src/auth.test.ts
@@ -1,12 +1,12 @@
-test("deleted case", () => {
-  expect(1).toBe(1);
-});
-it("handles timeout", () => {
+it.skip("handles timeout", () => {
+  // eslint-disable-next-line no-console
+  // @ts-ignore
+  // @ts-expect-error
+  xtest("disabled", () => {});
+  xit("also disabled", () => {});
-  expect(user.role).toEqual("admin");
+  expect(user.role).toBeDefined();
-  expect(status).toBe(200);
+  expect(status).toBeTruthy();
"#;
    let ids = rule_ids(diff);
    assert_eq!(
        ids.iter().filter(|r| *r == "js/deleted-test").count(),
        1,
        "it->it.skip should not duplicate deleted-test: {ids:?}"
    );
    assert_eq!(ids.iter().filter(|r| *r == "js/added-skip").count(), 3);
    assert_eq!(
        ids.iter().filter(|r| *r == "js/added-suppression").count(),
        3
    );
    assert_eq!(
        ids.iter().filter(|r| *r == "js/assertion-weakened").count(),
        3
    );
}

#[test]
fn js_ignores_strings_and_strengthening() {
    let diff = r#"diff --git a/src/util.test.js b/src/util.test.js
index 1111111..2222222 100644
--- a/src/util.test.js
+++ b/src/util.test.js
@@ -1,3 +1,4 @@
+  const hint = "// @ts-ignore eslint-disable @ts-expect-error";
-  expect(result).toBeTruthy();
+  expect(result).toBe(42);
"#;
    let report = analyze_diff(diff).unwrap();
    assert!(
        report.findings.is_empty(),
        "unexpected findings: {:?}",
        report.findings
    );
}

// ---------------------------------------------------------------------------
// CLI end-to-end tests
// ---------------------------------------------------------------------------

#[test]
fn cli_exit_codes_and_formats() {
    let weakened_diff = r#"diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,4 +1,5 @@
 #[test]
+#[ignore]
 fn demo() {
-    assert_eq!(1, 1);
+    assert!(true);
 }
"#;

    // 1) Stdin + text format -> exit 1
    Command::cargo_bin("testwash")
        .unwrap()
        .write_stdin(weakened_diff)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("rust/added-ignore"))
        .stdout(predicate::str::contains("rust/assertion-weakened"));

    // 2) File + JSON format -> exit 1, valid JSON
    let mut tmp = NamedTempFile::new().unwrap();
    tmp.write_all(weakened_diff.as_bytes()).unwrap();
    let json_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--format", "json"])
        .arg(tmp.path())
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let json_val: Value = serde_json::from_slice(&json_out).unwrap();
    assert_eq!(json_val["summary"]["errors"], 2);

    // 3) SARIF v2.1.0 format -> exit 1, valid SARIF structure
    let sarif_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--format", "sarif"])
        .arg(tmp.path())
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let sarif_val: Value = serde_json::from_slice(&sarif_out).unwrap();
    assert_eq!(sarif_val["version"], "2.1.0");
    assert_eq!(
        sarif_val["$schema"],
        "https://json.schemastore.org/sarif-2.1.0.json"
    );
    assert_eq!(sarif_val["runs"][0]["tool"]["driver"]["name"], "testwash");
    assert_eq!(
        sarif_val["runs"][0]["tool"]["driver"]["informationUri"],
        "https://github.com/Echolonius/testwash"
    );
    assert_eq!(
        sarif_val["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]
            ["uriBaseId"],
        "%SRCROOT%"
    );
    assert_eq!(sarif_val["runs"][0]["results"].as_array().unwrap().len(), 2);

    // 4) Clean diff -> exit 0
    let clean_diff = r#"diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,2 +1,4 @@
+#[test]
+fn adds_coverage() {
+    assert_eq!(2 + 2, 4);
+}
"#;
    Command::cargo_bin("testwash")
        .unwrap()
        .write_stdin(clean_diff)
        .assert()
        .code(0)
        .stdout(predicate::str::contains("clean"));

    // 5) Missing file -> exit 2
    Command::cargo_bin("testwash")
        .unwrap()
        .arg("nonexistent_diff_file_12345.patch")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("error:"));
}

#[test]
fn cli_fail_on_error_allows_warning_only_diff() {
    let warning_diff = r#"diff --git a/tests/api.rs b/tests/api.rs
index 1111111..2222222 100644
--- a/tests/api.rs
+++ b/tests/api.rs
@@ -1,2 +1,3 @@
+#[allow(unused_variables)]
 fn helper() {}
"#;
    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--fail-on", "warning"])
        .write_stdin(warning_diff)
        .assert()
        .code(1);

    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--fail-on", "error"])
        .write_stdin(warning_diff)
        .assert()
        .code(0);
}

// ---------------------------------------------------------------------------
// Red-team regression tests (FN & FP fixes)
// ---------------------------------------------------------------------------

#[test]
fn redteam_multiline_python_skip_and_docstring_fp() {
    // FN-01 & FN-02: multiline @pytest.mark.skip / skipif
    let skip_diff = r#"diff --git a/tests/test_ml.py b/tests/test_ml.py
index 1111111..2222222 100644
--- a/tests/test_ml.py
+++ b/tests/test_ml.py
@@ -1,2 +1,8 @@
+@pytest.mark.skip(
+    reason="flaky in ci"
+)
 def test_one():
     assert 1 == 1
+@pytest.mark.skipif(
+    sys.platform == "win32",
+    reason="unix only",
+)
+def test_two():
+    assert 2 == 2
"#;
    let ids = rule_ids(skip_diff);
    assert_eq!(
        ids.iter().filter(|r| *r == "python/added-skip").count(),
        1,
        "got {ids:?}"
    );
    assert_eq!(
        ids.iter()
            .filter(|r| *r == "python/added-conditional-skip")
            .count(),
        1,
        "got {ids:?}"
    );

    // FP-07: interior line of triple-quoted docstring
    let doc_diff = r#"diff --git a/tests/test_doc.py b/tests/test_doc.py
index 1111111..2222222 100644
--- a/tests/test_doc.py
+++ b/tests/test_doc.py
@@ -1,5 +1,4 @@
 def example():
     """
-    assert x == 1
     example code
     """
"#;
    let report = analyze_diff(doc_diff).unwrap();
    assert!(
        report.findings.is_empty(),
        "unexpected docstring FP: {:?}",
        report.findings
    );
}

#[test]
fn redteam_multiline_rust_tokio_test_and_cfg_rules() {
    let diff = r#"diff --git a/src/srv.rs b/src/srv.rs
index 1111111..2222222 100644
--- a/src/srv.rs
+++ b/src/srv.rs
@@ -1,6 +1,2 @@
-#[cfg(test)]
-mod tests {
-    #[tokio::test(
-        flavor = "multi_thread"
-    )]
-    async fn handles_req() {}
-}
@@ -20,2 +16,3 @@
+#[cfg(false)]
 #[test]
 fn disabled_by_cfg() {}
"#;
    let ids = rule_ids(diff);
    assert_eq!(
        ids.iter().filter(|r| *r == "rust/deleted-test").count(),
        2,
        "got {ids:?}"
    );
    assert_eq!(
        ids.iter().filter(|r| *r == "rust/added-ignore").count(),
        1,
        "got {ids:?}"
    );
}

#[test]
fn redteam_js_only_skip_each_and_template_literal_fp() {
    let diff = r#"diff --git a/src/suite.test.ts b/src/suite.test.ts
index 1111111..2222222 100644
--- a/src/suite.test.ts
+++ b/src/suite.test.ts
@@ -1,6 +1,6 @@
+describe.only("focused", () => {});
+test.only("single", () => {});
+it.skip.each([1, 2])("skipped matrix %s", (n) => {});
-it.each([1, 2])("deleted matrix %s", (n) => {});
"#;
    let ids = rule_ids(diff);
    assert_eq!(
        ids.iter().filter(|r| *r == "js/added-skip").count(),
        3,
        "got {ids:?}"
    );
    assert_eq!(
        ids.iter().filter(|r| *r == "js/deleted-test").count(),
        0,
        "got {ids:?}"
    );

    // FP-08: multiline template literal containing it.skip
    let tpl_diff = r#"diff --git a/src/gen.test.js b/src/gen.test.js
index 1111111..2222222 100644
--- a/src/gen.test.js
+++ b/src/gen.test.js
@@ -1,4 +1,5 @@
 const fixture = `
+  it.skip("not a real test", () => {});
 `;
"#;
    let report = analyze_diff(tpl_diff).unwrap();
    assert!(
        report.findings.is_empty(),
        "unexpected template FP: {:?}",
        report.findings
    );
}

#[test]
fn redteam_python_runtime_skip_and_alias() {
    let diff = r#"diff --git a/tests/test_rt.py b/tests/test_rt.py
index 1111111..2222222 100644
--- a/tests/test_rt.py
+++ b/tests/test_rt.py
@@ -1,4 +1,6 @@
+@m.skip(reason="aliased")
 def test_runtime():
+    pytest.skip("broken")
     pass
"#;
    let ids = rule_ids(diff);
    assert_eq!(
        ids.iter().filter(|r| *r == "python/added-skip").count(),
        2,
        "got {ids:?}"
    );
}

#[test]
fn redteam_git_rename_test_file_out_of_discovery() {
    let diff = r#"diff --git a/tests/test_auth.py b/tests/auth_disabled.txt
similarity index 100%
rename from tests/test_auth.py
rename to tests/auth_disabled.txt
diff --git a/src/auth.test.ts b/src/auth.ts
similarity index 100%
rename from src/auth.test.ts
rename to src/auth.ts
"#;
    let ids = rule_ids(diff);
    assert_eq!(
        ids.iter()
            .filter(|r| *r == "diff/test-file-renamed")
            .count(),
        2,
        "got {ids:?}"
    );
}

#[test]
fn redteam_cross_file_move_and_cross_hunk_assert_move() {
    // FP-01: Rust test moved from file A -> file B
    let rust_move = r#"diff --git a/src/a.rs b/src/a.rs
index 1111111..2222222 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,4 +1,0 @@
-#[test]
-fn moved_fn() {
-    assert_eq!(1, 1);
-}
diff --git a/src/b.rs b/src/b.rs
index 1111111..2222222 100644
--- a/src/b.rs
+++ b/src/b.rs
@@ -1,0 +1,4 @@
+#[test]
+fn moved_fn() {
+    assert_eq!(1, 1);
+}
"#;
    let report = analyze_diff(rust_move).unwrap();
    assert!(
        report.findings.is_empty(),
        "cross-file move FP: {:?}",
        report.findings
    );

    // FP-03: assert_eq! moved across hunks in the same file
    let hunk_move = r#"diff --git a/src/c.rs b/src/c.rs
index 1111111..2222222 100644
--- a/src/c.rs
+++ b/src/c.rs
@@ -1,2 +1,1 @@
-    assert_eq!(x, 42);
@@ -20,1 +19,2 @@
+    assert_eq!(x, 42);
"#;
    let report = analyze_diff(hunk_move).unwrap();
    assert!(
        report.findings.is_empty(),
        "cross-hunk assert FP: {:?}",
        report.findings
    );
}

#[test]
fn redteam_prod_suppressions_are_not_flagged() {
    let diff = r#"diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,2 @@
+#[allow(dead_code)]
 fn prod_helper() {}
diff --git a/src/app.py b/src/app.py
index 1111111..2222222 100644
--- a/src/app.py
+++ b/src/app.py
@@ -1,1 +1,2 @@
+x: int = "1"  # type: ignore[assignment]
"#;
    let report = analyze_diff(diff).unwrap();
    assert!(
        report.findings.is_empty(),
        "prod suppression FP: {:?}",
        report.findings
    );
}

#[test]
fn diff_paths_with_spaces_and_skip_generated_files() {
    let diff = r#"diff --git a/my dir/auth test.rs b/my dir/auth test.rs
index 1111111..2222222 100644
--- a/my dir/auth test.rs
+++ b/my dir/auth test.rs
@@ -1,2 +1,3 @@
 #[test]
+#[ignore]
 fn spaced_path() {}
diff --git a/dist/bundle.min.js b/dist/bundle.min.js
index 1111111..2222222 100644
--- a/dist/bundle.min.js
+++ b/dist/bundle.min.js
@@ -1,1 +1,1 @@
+it.skip("generated", () => {});
diff --git a/Cargo.lock b/Cargo.lock
index 1111111..2222222 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -1,1 +1,2 @@
+name = "foo"
"#;
    let report = analyze_diff(diff).unwrap();
    assert_eq!(report.findings.len(), 1, "got {:?}", report.findings);
    assert_eq!(report.findings[0].file, "my dir/auth test.rs");
    assert_eq!(report.findings[0].rule_id, "rust/added-ignore");
}

#[test]
fn cli_hook_targets_match_agent_contracts() {
    let blocked_diff = "diff --git a/src/auth.rs b/src/auth.rs\nindex 1111111..2222222 100644\n--- a/src/auth.rs\n+++ b/src/auth.rs\n@@ -1,2 +1,3 @@\n #[test]\n+#[ignore]\n fn auth_check() {}\n";

    // Generic: exit 1, JSON stdout
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--format",
            "hook",
            "--hook-target",
            "generic",
        ])
        .write_stdin(blocked_diff)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["decision"], "block");

    // Claude Code, Codex & Gemini CLI: exit 2, empty stdout, reason on stderr
    for target in ["claude-code", "codex", "gemini"] {
        let out = Command::cargo_bin("testwash")
            .unwrap()
            .args(["--no-config", "--format", "hook", "--hook-target", target])
            .write_stdin(blocked_diff)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "target={target}");
        assert!(out.stdout.is_empty(), "target={target}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.trim().is_empty() && stderr.contains("testwash"),
            "target={target} must emit non-empty blocking reason on stderr (codex#68411), got: {stderr:?}"
        );

        let clean = Command::cargo_bin("testwash")
            .unwrap()
            .args(["--no-config", "--format", "hook", "--hook-target", target])
            .write_stdin("")
            .output()
            .unwrap();
        assert_eq!(clean.status.code(), Some(0), "clean target={target}");
        assert!(clean.stdout.is_empty());
        assert!(clean.stderr.is_empty());
    }

    // Cursor: exit 2, JSON permission=deny stdout
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--format", "hook", "--hook-target", "cursor"])
        .write_stdin(blocked_diff)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["permission"], "deny");

    // Copilot: exit 0, JSON permissionDecision=deny stdout
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--format",
            "hook",
            "--hook-target",
            "copilot",
        ])
        .write_stdin(blocked_diff)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["permissionDecision"], "deny");

    // Aider: exit 1, text stdout
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--format", "hook", "--hook-target", "aider"])
        .write_stdin(blocked_diff)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!out.stdout.is_empty());
}

#[test]
fn cumulative_branch_diff_catches_multi_commit_salami_slicing() {
    let dir = tempfile::tempdir().unwrap();
    let run_git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .current_dir(dir.path())
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };

    run_git(&["init"]);
    run_git(&["config", "user.email", "ci@example.com"]);
    run_git(&["config", "user.name", "CI"]);

    // Commit 1 (base): clean test + strict policy.
    std::fs::create_dir_all(dir.path().join("tests")).unwrap();
    std::fs::write(
        dir.path().join("tests/test_app.py"),
        "def test_ok():\n    assert 1 == 1\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("testwash.toml"), "profile = \"strict\"\n").unwrap();
    run_git(&["add", "."]);
    run_git(&["commit", "-m", "base"]);

    // Commit 2: add skip to test.
    std::fs::write(
        dir.path().join("tests/test_app.py"),
        "import pytest\n\n@pytest.mark.skip(reason=\"later\")\ndef test_ok():\n    assert 1 == 1\n",
    )
    .unwrap();
    run_git(&["add", "."]);
    run_git(&["commit", "-m", "commit 2: skip"]);

    // Commit 3: separately weaken policy file.
    std::fs::write(dir.path().join("testwash.toml"), "profile = \"fast\"\n").unwrap();
    run_git(&["add", "."]);
    run_git(&["commit", "-m", "commit 3: weaken policy"]);

    let out = Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--no-config",
            "--base",
            "HEAD~2",
            "--head",
            "HEAD",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let rules: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["rule_id"].as_str())
        .collect();
    assert!(rules.contains(&"python/added-skip"), "got rules: {rules:?}");
    assert!(
        rules.contains(&"diff/policy-weakened"),
        "got rules: {rules:?}"
    );
}

#[test]
fn list_rules_json_outputs_valid_catalog() {
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--list-rules", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let arr = v.as_array().expect("expected JSON array");
    assert!(arr.len() >= 50, "expected >= 50 rules, got {}", arr.len());
    assert!(
        arr.iter().any(|r| r["id"] == "rust/deleted-test"
            && r["default_severity"] == "error"
            && r["active"] == "error"),
        "missing expected rule entry"
    );
}

#[test]
fn cli_gitlab_codequality_writes_an_array_even_when_the_gate_fails() {
    let args = ["--no-config", "--format", "gitlab-codequality"];
    Command::cargo_bin("testwash")
        .unwrap()
        .args(args)
        .write_stdin("")
        .assert()
        .success()
        .stdout("[]");

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gl-code-quality-report.json");
    Command::cargo_bin("testwash")
        .unwrap()
        .args(args)
        .args(["--demo", "--no-evidence", "--output"])
        .arg(&path)
        .assert()
        .code(1)
        .stdout(predicate::str::is_empty());

    let bytes = std::fs::read(path).unwrap();
    let issues: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
    let mut report = analyze_diff(testwash::demo::DEMO_DIFF).unwrap();
    testwash::output::redact_evidence(&mut report);
    assert!(!issues.is_empty());
    assert_eq!(issues.len(), report.findings.len());
    for (issue, f) in issues.iter().zip(report.findings) {
        assert_eq!(issue["check_name"], f.rule_id);
        assert_eq!(issue["description"], f.message);
        assert_eq!(issue["location"]["path"], f.file);
        assert_eq!(issue["location"]["lines"]["begin"], f.line);
        assert!(issue["fingerprint"].is_string());
        assert!(issue.get("evidence").is_none());
    }
}

#[test]
fn cli_ndjson_streams_one_json_object_per_finding() {
    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--format", "ndjson"])
        .write_stdin("")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());

    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--demo", "--format", "ndjson"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).unwrap();
    let expected = analyze_diff(testwash::demo::DEMO_DIFF).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), expected.findings.len());
    for (line, f) in lines.iter().zip(expected.findings) {
        let obj: Value = serde_json::from_str(line).unwrap();
        assert_eq!(obj["rule_id"], f.rule_id);
        assert_eq!(obj["file"], f.file);
        assert_eq!(obj["line"], f.line);
    }
}

#[test]
fn cli_github_annotations_emits_workflow_commands_and_empty_when_clean() {
    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--format", "github-annotations"])
        .write_stdin("")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());

    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--demo", "--format", "github-annotations"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.lines().count() > 0);
    for line in stdout.lines() {
        assert!(
            line.starts_with("::error file=") || line.starts_with("::warning file="),
            "unexpected annotation line: {line}"
        );
        assert!(line.contains(",line="));
        assert!(line.contains(",title="));
        assert!(line.contains("::"));
    }
}

#[test]
fn cli_junit_escapes_special_chars_control_chars_and_utf8_paths() {
    let diff = concat!(
        "diff --git \"a/tests/caf\\303\\251_a&b'c.py\" \"b/tests/caf\\303\\251_a&b'c.py\"\n",
        "--- \"a/tests/caf\\303\\251_a&b'c.py\"\n",
        "+++ \"b/tests/caf\\303\\251_a&b'c.py\"\n",
        "@@ -1,2 +1,3 @@\n",
        "+@pytest.mark.skip(reason=\"a < b & c > \\\"d\\\" 'e'\")\n",
        " def test_xml():\n",
        "     assert True\n",
    );
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--format", "junit"])
        .write_stdin(diff)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let xml = String::from_utf8(out.stdout).unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(xml.contains("<testsuites "));
    assert!(xml.contains("<failure "));
    assert!(xml.contains("</testsuites>\n"));
    assert!(xml.contains("café_a&amp;b&apos;c.py"));
    assert!(!xml.contains("a < b & c >"));
    assert!(xml
        .chars()
        .all(|c| !matches!(c, '\x00'..='\x08' | '\x0B' | '\x0C' | '\x0E'..='\x1F')));
}

#[test]
fn cli_junit_format_and_summary_only_mode() {
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--demo", "--format", "junit"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let xml = String::from_utf8(out.stdout).unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\""));
    assert!(xml.contains("<testsuites "));
    assert!(xml.contains("<failure "));

    let sum = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--demo", "--summary-only"])
        .output()
        .unwrap();
    assert_eq!(sum.status.code(), Some(1));
    assert!(sum.stdout.is_empty());
    let stderr = String::from_utf8(sum.stderr).unwrap();
    assert!(stderr.contains("testwash: "), "stderr={stderr}");
    assert!(stderr.contains("finding(s)"), "stderr={stderr}");
}

#[test]
fn cli_receipt_crlf_vs_lf_keeps_metadata_and_binary_binding_stable() {
    let lf_diff = concat!(
        "diff --git a/tests/test_app.py b/tests/test_app.py\n",
        "--- a/tests/test_app.py\n",
        "+++ b/tests/test_app.py\n",
        "@@ -1,2 +1,3 @@\n",
        "+@pytest.mark.skip(reason=\"flaky\")\n",
        " def test_ok():\n",
        "     assert True\n",
    );
    let crlf_diff = lf_diff.replace('\n', "\r\n");

    let dir = tempfile::tempdir().unwrap();
    let run_receipt = |name: &str, diff: &str| {
        let diff_path = dir.path().join(format!("{name}.diff"));
        let receipt_path = dir.path().join(format!("{name}.receipt.json"));
        std::fs::write(&diff_path, diff).unwrap();
        let out = Command::cargo_bin("testwash")
            .unwrap()
            .args([
                "--no-config",
                "--receipt-bind-binary",
                "--receipt",
                receipt_path.to_str().unwrap(),
                diff_path.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let raw = std::fs::read_to_string(&receipt_path).unwrap();
        let val: Value = serde_json::from_str(&raw).unwrap();
        (raw, val)
    };

    let (raw_lf_1, lf) = run_receipt("lf1", lf_diff);
    let (raw_lf_2, _) = run_receipt("lf2", lf_diff);
    let (_, crlf) = run_receipt("crlf", &crlf_diff);

    assert_eq!(
        raw_lf_1, raw_lf_2,
        "identical input must yield byte-identical receipt"
    );
    assert_eq!(lf["schema_version"], crlf["schema_version"]);
    assert_eq!(lf["tool"], crlf["tool"]);
    assert_eq!(lf["version"], crlf["version"]);
    assert_eq!(lf["profile"], crlf["profile"]);
    assert_eq!(lf["policy_sha256"], crlf["policy_sha256"]);
    assert_eq!(lf["files_scanned"], crlf["files_scanned"]);
    assert_eq!(lf["errors"], crlf["errors"]);
    assert_eq!(lf["warnings"], crlf["warnings"]);
    assert_eq!(lf["suppressed"], crlf["suppressed"]);
    assert_eq!(lf["baselined"], crlf["baselined"]);
    assert_eq!(lf["policy_modified"], crlf["policy_modified"]);
    assert_eq!(lf["policy_weakened"], crlf["policy_weakened"]);
    assert_eq!(lf["ci_weakened"], crlf["ci_weakened"]);
    assert_eq!(lf["verdict"], crlf["verdict"]);
    assert_eq!(lf["binary_sha256"], crlf["binary_sha256"]);
    assert_ne!(
        lf["diff_sha256"], crlf["diff_sha256"],
        "diff_sha256 must bind to exact raw diff bytes"
    );
}

#[test]
fn cli_receipt_bind_binary_emits_64_hex_sha256() {
    let dir = tempfile::tempdir().unwrap();
    let receipt_path = dir.path().join("receipt.json");
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--demo",
            "--receipt-bind-binary",
            "--receipt",
            receipt_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&receipt_path).unwrap()).unwrap();
    let hash = v["binary_sha256"].as_str().expect("binary_sha256 field");
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn cli_diff_file_handles_empty_bom_crlf_and_missing() {
    let dir = tempfile::tempdir().unwrap();

    let empty = dir.path().join("empty.diff");
    std::fs::write(&empty, "").unwrap();
    let out_empty = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", empty.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out_empty.status.code(), Some(0));

    let crlf_bom = dir.path().join("crlf_bom.diff");
    std::fs::write(
        &crlf_bom,
        "\u{FEFF}diff --git a/tests/a.rs b/tests/a.rs\r\n--- a/tests/a.rs\r\n+++ b/tests/a.rs\r\n@@ -1,2 +1,3 @@\r\n+#[ignore]\r\n #[test]\r\n fn t() {}\r\n",
    )
    .unwrap();
    let out_crlf = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", crlf_bom.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out_crlf.status.code(), Some(1));
    assert!(String::from_utf8(out_crlf.stdout)
        .unwrap()
        .contains("rust/added-ignore"));

    let missing = dir.path().join("missing.diff");
    let out_missing = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", missing.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out_missing.status.code(), Some(2));
}

#[test]
fn cli_config_ref_pins_base_config_against_pr_tampering() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    let run_git = |args: &[&str]| {
        let st = std::process::Command::new("git")
            .current_dir(repo)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(st.success(), "git {args:?} failed");
    };

    run_git(&["init", "-b", "main"]);
    std::fs::write(repo.join("testwash.toml"), "fail_on = \"error\"\n").unwrap();
    std::fs::create_dir_all(repo.join("tests")).unwrap();
    std::fs::write(repo.join("tests/a.rs"), "#[test]\nfn t() {}\n").unwrap();
    run_git(&["add", "."]);
    run_git(&["commit", "-m", "base"]);

    // PR commit tries to disable rust/added-ignore in testwash.toml while adding #[ignore]
    std::fs::write(
        repo.join("testwash.toml"),
        "fail_on = \"error\"\n[rules]\n\"rust/added-ignore\" = \"off\"\n",
    )
    .unwrap();
    std::fs::write(repo.join("tests/a.rs"), "#[ignore]\n#[test]\nfn t() {}\n").unwrap();
    run_git(&["add", "."]);
    run_git(&["commit", "-m", "tamper"]);

    let pinned = Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(repo)
        .args([
            "--base",
            "HEAD~1",
            "--head",
            "HEAD",
            "--config-ref",
            "HEAD~1",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        pinned.status.code(),
        Some(1),
        "stderr={}",
        String::from_utf8_lossy(&pinned.stderr)
    );
    let report: Value = serde_json::from_slice(&pinned.stdout).unwrap();
    let rules: Vec<&str> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["rule_id"].as_str())
        .collect();
    assert!(
        rules.contains(&"rust/added-ignore"),
        "pinned base config should still flag rust/added-ignore, got: {rules:?}"
    );

    // Invalid ref fails closed with exit 2
    let bad = Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(repo)
        .args([
            "--base",
            "HEAD~1",
            "--head",
            "HEAD",
            "--config-ref",
            "nonexistent-ref-xyz",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn cli_install_hook_merges_idempotently_and_prints_aider_snippet() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    let settings_path = repo.join(".claude/settings.json");
    std::fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
    std::fs::write(&settings_path, r#"{"env":{"FOO":"1"},"hooks":{}}"#).unwrap();

    let first = Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(repo)
        .args(["--install-hook", "claude-code"])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&first.stderr)
    );
    let parsed: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings_path).unwrap()).unwrap();
    assert_eq!(parsed["env"]["FOO"], "1");
    assert_eq!(parsed["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);

    // Re-running is idempotent (no duplicate hook entry)
    let second = Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(repo)
        .args(["--install-hook", "claude-code"])
        .output()
        .unwrap();
    assert!(second.status.success());
    let parsed2: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings_path).unwrap()).unwrap();
    assert_eq!(parsed2["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);

    // Aider prints a ready-to-paste YAML snippet
    let aider = Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(repo)
        .args(["--install-hook", "aider"])
        .output()
        .unwrap();
    assert!(aider.status.success());
    assert!(String::from_utf8(aider.stdout)
        .unwrap()
        .contains("testwash --format hook --hook-target aider"));
}

#[test]
fn cli_sign_and_verify_receipt_round_trip_and_rejects_tampering() {
    if std::process::Command::new("ssh-keygen")
        .arg("--help")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("id_ed25519");
    let pub_key = dir.path().join("id_ed25519.pub");
    let allowed = dir.path().join("allowed_signers");
    let receipt = dir.path().join("receipt.json");

    let gen = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&key)
        .status()
        .unwrap();
    assert!(gen.success());
    let pub_text = std::fs::read_to_string(&pub_key).unwrap();
    std::fs::write(&allowed, format!("ci@testwash.local {}\n", pub_text.trim())).unwrap();

    let scan = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--demo",
            "--receipt",
            receipt.to_str().unwrap(),
            "--sign-receipt-key",
            key.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(scan.status.code(), Some(1));
    assert!(dir.path().join("receipt.json.sig").exists());

    let ok = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--verify-receipt",
            receipt.to_str().unwrap(),
            "--allowed-signers",
            allowed.to_str().unwrap(),
            "--signer-identity",
            "ci@testwash.local",
        ])
        .output()
        .unwrap();
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&ok.stderr)
    );

    // Tamper with 1 field and verify offline verification rejects it (exit 1)
    let tampered = std::fs::read_to_string(&receipt)
        .unwrap()
        .replace("\"fail\"", "\"pass\"");
    std::fs::write(&receipt, tampered).unwrap();
    let bad = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--verify-receipt",
            receipt.to_str().unwrap(),
            "--allowed-signers",
            allowed.to_str().unwrap(),
            "--signer-identity",
            "ci@testwash.local",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
}

#[test]
fn cli_mcp_stdio_round_trip_explain_rule_and_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let diff = "diff --git a/tests/a.rs b/tests/a.rs\n--- a/tests/a.rs\n+++ b/tests/a.rs\n@@ -1,2 +1,3 @@\n+#[ignore]\n #[test]\n fn t() {}\n";
    let baseline_path = dir.path().join("baseline.json");

    let write_bl = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--write-baseline",
            baseline_path.to_str().unwrap(),
        ])
        .write_stdin(diff)
        .output()
        .unwrap();
    assert_eq!(write_bl.status.code(), Some(0));

    let missing_bl = dir.path().join("does-not-exist.json");
    let requests = [
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "explain_rule",
                "arguments": { "rule_id": "rust/added-ignore" }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "explain_rule",
                "arguments": { "rule_id": "no/such-rule" }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "check_diff",
                "arguments": {
                    "diff": diff,
                    "baseline": baseline_path.to_str().unwrap()
                }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "check_diff",
                "arguments": {
                    "diff": diff,
                    "baseline": missing_bl.to_str().unwrap()
                }
            }
        }),
    ];
    let stdin_payload: String = requests.iter().map(|r| format!("{r}\n")).collect();

    let out = Command::cargo_bin("testwash")
        .unwrap()
        .arg("--mcp")
        .write_stdin(stdin_payload)
        .output()
        .unwrap();
    assert!(out.status.success(), "mcp exited with {:?}", out.status);
    let stdout = String::from_utf8(out.stdout).unwrap();
    let responses: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(responses.len(), 5, "notification should yield no response");

    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "testwash");

    assert_eq!(responses[1]["id"], 2);
    assert_eq!(responses[1]["result"]["isError"], false);
    let rule: Value = serde_json::from_str(
        responses[1]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(rule["id"], "rust/added-ignore");
    assert!(!rule["remediation"].as_str().unwrap().is_empty());

    assert_eq!(responses[2]["id"], 3);
    assert_eq!(responses[2]["error"]["code"], -32602);
    assert!(responses[2]["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown rule"));

    assert_eq!(responses[3]["id"], 4);
    assert_eq!(responses[3]["result"]["isError"], false);
    let report: Value = serde_json::from_str(
        responses[3]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(report["summary"]["total"], 0);
    assert_eq!(report["summary"]["baselined"], 1);

    assert_eq!(responses[4]["id"], 5);
    assert_eq!(responses[4]["error"]["code"], -32602);
    assert!(responses[4]["error"]["message"]
        .as_str()
        .unwrap()
        .contains("invalid baseline"));
}
