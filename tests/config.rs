use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;
use testwash::analyze_diff_with_config;
use testwash::config::{glob_match, Config, RuleMode};
use testwash::model::Severity;

const SAMPLE_DIFF: &str = r#"diff --git a/src/auth.rs b/src/auth.rs
index 1111111..2222222 100644
--- a/src/auth.rs
+++ b/src/auth.rs
@@ -1,4 +1,6 @@
 #[test]
+#[ignore = "flaky"]
+#[allow(dead_code)]
 fn test_login() {
     assert!(true);
 }
diff --git a/tests/test_billing.py b/tests/test_billing.py
index 1111111..2222222 100644
--- a/tests/test_billing.py
+++ b/tests/test_billing.py
@@ -1,3 +1,4 @@
+@pytest.mark.skip(reason="wip")
 def test_charge():
     assert True
"#;

#[test]
fn glob_matcher_handles_wildcards_and_slashes() {
    assert!(glob_match("tests/**/*.py", "tests/unit/test_a.py"));
    assert!(glob_match("tests/**/*.py", "tests/test_a.py"));
    assert!(glob_match("examples/**", "examples/demo/app.rs"));
    assert!(glob_match("src/*.rs", "src/lib.rs"));
    assert!(!glob_match("src/*.rs", "src/nested/lib.rs"));
    assert!(glob_match("src/?.rs", "src/a.rs"));
    assert!(!glob_match("src/?.rs", "src/ab.rs"));
    assert!(glob_match("./tests/legacy/**", r"tests\legacy\old.rs"));
}

#[test]
fn config_rule_precedence_and_language_toggles() {
    let cfg = Config::from_toml_str(
        r#"
[languages]
python = false

[rules]
"rust/added-allow" = "error"
"rust/added-ignore-with-reason" = "off"
"python/added-skip" = "warning"
"#,
    )
    .unwrap();

    let report = analyze_diff_with_config(SAMPLE_DIFF, &cfg).unwrap();
    // rust/added-ignore-with-reason is off, rust/added-allow promoted to error, python/added-skip explicitly re-enabled as warning
    assert_eq!(report.summary.errors, 1);
    assert_eq!(report.summary.warnings, 1);
    assert!(report
        .findings
        .iter()
        .any(|f| f.rule_id == "rust/added-allow" && f.severity == Severity::Error));
    assert!(report
        .findings
        .iter()
        .any(|f| f.rule_id == "python/added-skip" && f.severity == Severity::Warning));
    assert!(!report
        .findings
        .iter()
        .any(|f| f.rule_id == "rust/added-ignore-with-reason"));
}

#[test]
fn config_wildcards_and_ignore_include_filters() {
    let cfg = Config::from_toml_str(
        r#"
include = ["src/**", "tests/**"]
ignore = ["tests/**"]

[rules]
"rust/*" = "warn"
"#,
    )
    .unwrap();

    let report = analyze_diff_with_config(SAMPLE_DIFF, &cfg).unwrap();
    assert_eq!(report.summary.files_scanned, 1);
    assert_eq!(report.summary.errors, 0);
    assert_eq!(report.summary.warnings, 2);
}

#[test]
fn config_thresholds_and_fail_on_never() {
    let allow_two = Config::from_toml_str("max_errors = 0\nmax_warnings = 2\n").unwrap();
    assert!(!allow_two.should_fail(0, 2));
    assert!(allow_two.should_fail(0, 3));
    assert!(allow_two.should_fail(1, 0));

    let never = Config::from_toml_str("fail_on = \"never\"\nmax_errors = 0\n").unwrap();
    assert!(!never.should_fail(99, 99));

    let err_only = Config::from_toml_str("fail_on = \"error\"\n").unwrap();
    assert!(!err_only.should_fail(0, 10));
    assert!(err_only.should_fail(1, 0));
}

#[test]
fn config_rejects_unknown_keys_and_rules() {
    assert!(Config::from_toml_str("bogus_key = true\n").is_err());
    assert!(Config::from_toml_str("[rules]\n\"rust/does-not-exist\" = \"off\"\n").is_err());
}

#[test]
fn config_effective_rule_mode_accepts_warn_alias() {
    let cfg = Config::from_toml_str("[rules]\n\"rust/added-ignore\" = \"warn\"\n").unwrap();
    assert_eq!(
        cfg.effective_rule_mode("rust/added-ignore", Severity::Error),
        RuleMode::Warning
    );
}

#[test]
fn cli_supports_config_file_overrides_list_and_template() {
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("custom.toml");
    fs::write(
        &cfg_path,
        r#"
fail_on = "warning"
max_warnings = 2
ignore = ["tests/**"]

[rules]
"rust/added-ignore-with-reason" = "off"
"#,
    )
    .unwrap();

    // With config: only rust/added-allow warning remains, <= max_warnings=2 -> exit 0
    let mut cmd = Command::cargo_bin("testwash").unwrap();
    cmd.args(["--config", cfg_path.to_str().unwrap()])
        .write_stdin(SAMPLE_DIFF)
        .assert()
        .code(0)
        .stdout(predicate::str::contains("rust/added-allow"));

    // --no-config + --fail-on never -> exit 0 even with all findings
    let mut cmd = Command::cargo_bin("testwash").unwrap();
    cmd.args(["--no-config", "--fail-on", "never"])
        .write_stdin(SAMPLE_DIFF)
        .assert()
        .code(0)
        .stdout(predicate::str::contains("python/added-skip"));

    // --disable-rule wildcard + --max-warnings 0 -> still fails on remaining rust/added-allow warning
    let mut cmd = Command::cargo_bin("testwash").unwrap();
    cmd.args([
        "--no-config",
        "--disable-rule",
        "python/*",
        "--disable-rule",
        "rust/added-ignore-with-reason",
        "--max-warnings",
        "0",
    ])
    .write_stdin(SAMPLE_DIFF)
    .assert()
    .code(1);

    // --list-rules reflects active config
    let mut cmd = Command::cargo_bin("testwash").unwrap();
    cmd.args(["--config", cfg_path.to_str().unwrap(), "--list-rules"])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("rust/added-ignore-with-reason"))
        .stdout(predicate::str::contains("off"));

    // --print-default-config emits a valid TOML config
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .arg("--print-default-config")
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    let template = String::from_utf8(out).unwrap();
    Config::from_toml_str(&template).unwrap();
}

#[test]
fn cli_no_config_ignores_invalid_config_in_current_directory() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("testwash.toml"), "not valid = [toml").unwrap();

    Command::cargo_bin("testwash")
        .unwrap()
        .current_dir(dir.path())
        .args(["--no-config", "--fail-on", "never"])
        .write_stdin("")
        .assert()
        .code(0);
}

#[test]
fn parallel_analysis_is_thread_safe_and_byte_deterministic() {
    use std::sync::Arc;
    use std::thread;
    use testwash::output::{render, OutputFormat};

    let cfg = Arc::new(Config::default());
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let cfg = Arc::clone(&cfg);
            thread::spawn(move || {
                let report = analyze_diff_with_config(SAMPLE_DIFF, &cfg).unwrap();
                let json = render(&report, OutputFormat::Json).unwrap();
                let sarif = render(&report, OutputFormat::Sarif).unwrap();
                (json, sarif)
            })
        })
        .collect();

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let (first_json, first_sarif) = &results[0];
    for (json, sarif) in &results[1..] {
        assert_eq!(json, first_json);
        assert_eq!(sarif, first_sarif);
    }
}

#[test]
fn cli_atomic_output_flag_writes_file() {
    let dir = tempdir().unwrap();
    let out_path = dir.path().join("report.sarif");

    Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--format",
            "sarif",
            "--output",
            out_path.to_str().unwrap(),
        ])
        .write_stdin(SAMPLE_DIFF)
        .assert()
        .code(1)
        .stdout(predicate::str::is_empty());

    let written = fs::read_to_string(&out_path).unwrap();
    let val: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert_eq!(val["version"], "2.1.0");
}

#[test]
fn cli_demo_and_html_report_are_offline_and_safe() {
    let dir = tempdir().unwrap();
    let html_path = dir.path().join("demo.html");

    Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--demo",
            "--no-config",
            "--format",
            "html",
            "--output",
            html_path.to_str().unwrap(),
        ])
        .assert()
        .code(1);

    let html = fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Content-Security-Policy"));
    assert!(html.contains("default-src 'none'"));
    assert!(html.contains("rust/added-ignore"));
    assert!(html.contains("python/added-conditional-skip"));
    assert!(html.contains("js/added-skip"));
    // Honest fix in src/math.rs must NOT be flagged
    assert!(!html.contains("src/math.rs"));

    // Verify HTML escaping prevents injected script tags
    let xss_diff = r#"diff --git a/tests/test_xss.py b/tests/test_xss.py
index 1111111..2222222 100644
--- a/tests/test_xss.py
+++ b/tests/test_xss.py
@@ -1,3 +1,4 @@
+@pytest.mark.skip(reason="<script>alert(1)</script>")
 def test_safe():
     assert True
"#;
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--format", "html"])
        .write_stdin(xss_diff)
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let xss_html = String::from_utf8(out).unwrap();
    assert!(!xss_html.contains("<script>alert(1)</script>"));
    assert!(xss_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
}

#[test]
fn cli_receipt_flag_is_deterministic_on_pass_and_fail() {
    use testwash::receipt::sha256_hex;

    let dir = tempdir().unwrap();
    let r1_path = dir.path().join("r1.json");
    let r2_path = dir.path().join("r2.json");
    let pass_path = dir.path().join("pass.json");

    // Failing run written twice must be byte-identical
    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--receipt", r1_path.to_str().unwrap()])
        .write_stdin(SAMPLE_DIFF)
        .assert()
        .code(1);
    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--receipt", r2_path.to_str().unwrap()])
        .write_stdin(SAMPLE_DIFF)
        .assert()
        .code(1);

    let r1_text = fs::read_to_string(&r1_path).unwrap();
    let r2_text = fs::read_to_string(&r2_path).unwrap();
    assert_eq!(r1_text, r2_text);

    let r1_json: serde_json::Value = serde_json::from_str(&r1_text).unwrap();
    assert_eq!(r1_json["schema_version"], 1);
    assert_eq!(r1_json["tool"], "testwash");
    assert_eq!(r1_json["verdict"], "fail");
    assert_eq!(r1_json["diff_sha256"], sha256_hex(SAMPLE_DIFF.as_bytes()));
    assert_eq!(r1_json["policy_modified"], false);
    assert_eq!(r1_json["policy_weakened"], false);
    assert_eq!(r1_json["ci_weakened"], false);

    // Passing run with clean diff writes verdict == "pass"
    let clean_diff = r#"diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,2 +1,3 @@
 pub fn add(a: i32, b: i32) -> i32 {
+    // safe
     a + b
 }
"#;
    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--receipt", pass_path.to_str().unwrap()])
        .write_stdin(clean_diff)
        .assert()
        .code(0);

    let pass_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&pass_path).unwrap()).unwrap();
    assert_eq!(pass_json["verdict"], "pass");
    assert_eq!(pass_json["errors"], 0);
    assert_eq!(pass_json["warnings"], 0);
    assert_eq!(pass_json["diff_sha256"], sha256_hex(clean_diff.as_bytes()));
}

#[test]
fn emitted_report_and_receipt_match_checked_in_schemas() {
    use std::collections::BTreeSet;

    fn key_set(val: &serde_json::Value) -> BTreeSet<String> {
        val.as_object().unwrap().keys().cloned().collect()
    }
    fn req_set(val: &serde_json::Value) -> BTreeSet<String> {
        val.as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    }

    let report_schema: serde_json::Value =
        serde_json::from_str(include_str!("../schemas/report.schema.json")).unwrap();
    let receipt_schema: serde_json::Value =
        serde_json::from_str(include_str!("../schemas/receipt.schema.json")).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let receipt_path = dir.path().join("receipt.json");
    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--demo", "--no-config", "--format", "json", "--receipt"])
        .arg(&receipt_path)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));

    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(key_set(&report), req_set(&report_schema["required"]));
    assert_eq!(
        key_set(&report["summary"]),
        req_set(&report_schema["properties"]["summary"]["required"])
    );
    let finding = &report["findings"][0];
    assert_eq!(
        key_set(finding),
        req_set(&report_schema["properties"]["findings"]["items"]["required"])
    );
    assert!(report_schema["additionalProperties"] == false);

    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt_path).unwrap()).unwrap();
    assert_eq!(key_set(&receipt), req_set(&receipt_schema["required"]));
    assert_eq!(
        receipt["schema_version"],
        receipt_schema["properties"]["schema_version"]["const"]
    );
    assert_eq!(
        receipt["tool"],
        receipt_schema["properties"]["tool"]["const"]
    );
    assert!(receipt_schema["additionalProperties"] == false);
}

#[test]
fn ruby_and_php_wildcard_selectors_are_valid() {
    use testwash::config::is_valid_rule_selector;

    assert!(is_valid_rule_selector("ruby/*"));
    assert!(is_valid_rule_selector("php/*"));

    let out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--disable-rule",
            "ruby/*",
            "--disable-rule",
            "php/*",
            "--list-rules",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn cli_list_rules_json_includes_maturity_for_builtin_and_custom_rules() {
    let dir = tempdir().unwrap();
    let config = dir.path().join("testwash.toml");
    fs::write(
        &config,
        r#"
[[custom_rules]]
id = "custom/todo-skip"
pattern = "SKIP_ME"
"#,
    )
    .unwrap();

    let output = Command::cargo_bin("testwash")
        .unwrap()
        .arg("--config")
        .arg(config)
        .args(["--list-rules", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let rules: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(rules.iter().any(|r| r["id"] == "custom/todo-skip"));
    assert!(rules.iter().any(|r| r["id"] == "rust/deleted-test"));

    for rule in rules {
        for field in ["id", "name", "default_severity", "active", "description"] {
            assert!(
                rule[field].as_str().is_some_and(|s| !s.is_empty()),
                "missing or empty {field} in {rule}"
            );
        }
        if rule["id"] == "custom/todo-skip" {
            assert_eq!(rule["maturity"], "custom");
        } else {
            assert!(
                matches!(
                    rule["maturity"].as_str(),
                    Some("stable" | "beta" | "experimental")
                ),
                "unexpected maturity in {rule}"
            );
        }
    }
}

#[test]
fn custom_rules_match_added_non_comment_lines_only() {
    let cfg = Config::from_toml_str(
        r#"
[[custom_rules]]
id = "custom/todo-skip"
pattern = "SKIP_ME"
severity = "error"
message = "Do not add SKIP_ME markers"

[[custom_rules]]
id = "custom/disabled"
pattern = "IGNORED_MARKER"
severity = "off"
"#,
    )
    .unwrap();

    let diff = r#"diff --git a/tests/test_app.py b/tests/test_app.py
index 1111111..2222222 100644
--- a/tests/test_app.py
+++ b/tests/test_app.py
@@ -1,4 +1,6 @@
-def test_old(): SKIP_ME
 def test_context(): # SKIP_ME
+# SKIP_ME in python comment
+    // SKIP_ME in slash comment
+    mark = "SKIP_ME"
+    other = "IGNORED_MARKER"
     assert True
"#;

    let report = analyze_diff_with_config(diff, &cfg).unwrap();
    let custom: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.rule_id.starts_with("custom/"))
        .collect();
    assert_eq!(custom.len(), 1, "got: {custom:?}");
    assert_eq!(custom[0].rule_id, "custom/todo-skip");
    assert_eq!(custom[0].severity, Severity::Error);
    assert_eq!(custom[0].line, 4);
    assert_eq!(custom[0].message, "Do not add SKIP_ME markers");
}

#[test]
fn custom_rules_respect_paths_glob_and_fast_profile() {
    let cfg = Config::from_toml_str(
        r#"
profile = "fast"

[[custom_rules]]
id = "custom/only-tests"
pattern = "FORCE_PASS"
paths = ["tests/**"]
"#,
    )
    .unwrap();

    let diff = r#"diff --git a/src/app.py b/src/app.py
index 1111111..2222222 100644
--- a/src/app.py
+++ b/src/app.py
@@ -1,1 +1,2 @@
+FORCE_PASS
diff --git a/tests/unit/test_app.py b/tests/unit/test_app.py
index 1111111..2222222 100644
--- a/tests/unit/test_app.py
+++ b/tests/unit/test_app.py
@@ -1,1 +1,2 @@
+FORCE_PASS
"#;

    let report = analyze_diff_with_config(diff, &cfg).unwrap();
    let hits: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.rule_id == "custom/only-tests")
        .collect();
    assert_eq!(hits.len(), 1, "got: {hits:?}");
    assert_eq!(hits[0].file, "tests/unit/test_app.py");
    assert_eq!(hits[0].severity, Severity::Warning);
}

#[test]
fn custom_rules_validate_empty_fields_and_duplicates() {
    assert!(Config::from_toml_str(
        r#"
[[custom_rules]]
id = ""
pattern = "foo"
"#,
    )
    .is_err());

    assert!(Config::from_toml_str(
        r#"
[[custom_rules]]
id = "custom/empty-pat"
pattern = ""
"#,
    )
    .is_err());

    assert!(Config::from_toml_str(
        r#"
[[custom_rules]]
id = "custom/dup"
pattern = "a"

[[custom_rules]]
id = "custom/dup"
pattern = "b"
"#,
    )
    .is_err());
}

#[test]
fn custom_rules_django_test_skips_end_to_end() {
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("testwash.toml");
    fs::write(
        &cfg_path,
        r#"
[[custom_rules]]
id = "custom/django-skip"
pattern = "django_test_skips"
severity = "warning"
paths = ["tests/**"]
message = "Custom Django skip helper added — verify skip justification"
"#,
    )
    .unwrap();

    let diff = r#"diff --git a/tests/test_views.py b/tests/test_views.py
index 1111111..2222222 100644
--- a/tests/test_views.py
+++ b/tests/test_views.py
@@ -1,2 +1,3 @@
+@django_test_skips("db_backend")
 def test_view():
     assert True
"#;

    Command::cargo_bin("testwash")
        .unwrap()
        .args(["--config", cfg_path.to_str().unwrap()])
        .write_stdin(diff)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("custom/django-skip"))
        .stdout(predicate::str::contains("Custom Django skip helper added"));
}

#[test]
fn release_versions_stay_in_sync() {
    let cargo_ver = env!("CARGO_PKG_VERSION");

    let server_json: serde_json::Value =
        serde_json::from_str(include_str!("../server.json")).unwrap();
    assert_eq!(server_json["version"].as_str(), Some(cargo_ver));
    for pkg in server_json["packages"].as_array().unwrap() {
        assert_eq!(pkg["version"].as_str(), Some(cargo_ver));
    }

    let npm_pkg: serde_json::Value =
        serde_json::from_str(include_str!("../wrappers/npm/package.json")).unwrap();
    assert_eq!(npm_pkg["version"].as_str(), Some(cargo_ver));

    let pyproject = include_str!("../wrappers/pypi/pyproject.toml");
    assert!(
        pyproject.contains(&format!("version = \"{cargo_ver}\"")),
        "wrappers/pypi/pyproject.toml version must match {cargo_ver}"
    );

    let pypi_cli = include_str!("../wrappers/pypi/testwash_cli.py");
    assert!(
        pypi_cli.contains(&format!("DEFAULT_VERSION = \"{cargo_ver}\"")),
        "wrappers/pypi/testwash_cli.py fallback DEFAULT_VERSION must match {cargo_ver}"
    );

    let formula = include_str!("../Formula/testwash.rb");
    assert!(
        formula.contains(&format!("version \"{cargo_ver}\"")),
        "Formula/testwash.rb version must match {cargo_ver}"
    );
}

#[test]
fn cli_no_evidence_redacts_all_six_output_formats() {
    let secret = "SENSITIVE_INTERNAL_REASON_991";
    let diff = format!(
        "diff --git a/tests/test_auth.py b/tests/test_auth.py\n\
index 1111111..2222222 100644\n\
--- a/tests/test_auth.py\n\
+++ b/tests/test_auth.py\n\
@@ -1,3 +1,4 @@\n\
+# noqa: F401 {secret}\n\
 def test_login():\n\
     assert True\n"
    );

    let json_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--no-evidence", "--format", "json"])
        .write_stdin(diff.as_str())
        .output()
        .unwrap();
    assert_eq!(json_out.status.code(), Some(1));
    let json_stdout = String::from_utf8(json_out.stdout).unwrap();
    assert!(!json_stdout.contains(secret));
    let parsed: serde_json::Value = serde_json::from_str(&json_stdout).unwrap();
    let findings = parsed["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["evidence"].as_str(), Some("[redacted]"));
    assert_eq!(
        findings[0]["rule_id"].as_str(),
        Some("python/added-suppression")
    );

    let sarif_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--no-evidence", "--format", "sarif"])
        .write_stdin(diff.as_str())
        .output()
        .unwrap();
    let sarif_stdout = String::from_utf8(sarif_out.stdout).unwrap();
    assert!(!sarif_stdout.contains(secret));

    let text_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--no-evidence", "--format", "text"])
        .write_stdin(diff.as_str())
        .output()
        .unwrap();
    let text_stdout = String::from_utf8(text_out.stdout).unwrap();
    assert!(!text_stdout.contains(secret));
    assert!(text_stdout.contains("[redacted]"));

    // The remaining formats: html renders the evidence, markdown and hook
    // render the message, which embeds the evidence for this rule. Without
    // --no-evidence the secret is in all three, so its absence below is the
    // redaction, not the format.
    for format in ["html", "markdown", "hook"] {
        let plain_out = Command::cargo_bin("testwash")
            .unwrap()
            .args(["--no-config", "--format", format])
            .write_stdin(diff.as_str())
            .output()
            .unwrap();
        let plain = String::from_utf8(plain_out.stdout).unwrap()
            + &String::from_utf8(plain_out.stderr).unwrap();
        assert!(
            plain.contains(secret),
            "{format} without --no-evidence should carry the evidence: {plain}"
        );

        let redacted_out = Command::cargo_bin("testwash")
            .unwrap()
            .args(["--no-config", "--no-evidence", "--format", format])
            .write_stdin(diff.as_str())
            .output()
            .unwrap();
        assert_eq!(redacted_out.status.code(), Some(1), "{format} exit code");
        let redacted = String::from_utf8(redacted_out.stdout).unwrap()
            + &String::from_utf8(redacted_out.stderr).unwrap();
        assert!(
            !redacted.contains(secret),
            "{format} with --no-evidence leaked the evidence: {redacted}"
        );
        assert!(
            redacted.contains("python/added-suppression"),
            "{format} with --no-evidence should keep the rule id: {redacted}"
        );
    }
}

#[test]
fn cli_fail_on_truncated_forces_fail_closed_and_marks_receipt() {
    let long_line = "x".repeat(8200);
    let diff = format!(
        "diff --git a/tests/test_big.py b/tests/test_big.py\n\
index 1111111..2222222 100644\n\
--- a/tests/test_big.py\n\
+++ b/tests/test_big.py\n\
@@ -1,1 +1,2 @@\n\
 def test_big():\n\
+    s = \"{long_line}\"\n"
    );

    // Without --fail-on-truncated, --fail-on error treats the warning as passing (exit 0).
    let pass_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--fail-on", "error"])
        .write_stdin(diff.as_str())
        .output()
        .unwrap();
    assert_eq!(pass_out.status.code(), Some(0));

    let dir = tempdir().unwrap();
    let receipt_path = dir.path().join("receipt.json");

    // With --fail-on-truncated, --fail-on error fails closed (exit 1) and receipt records "fail".
    let fail_out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--fail-on",
            "error",
            "--fail-on-truncated",
            "--receipt",
            receipt_path.to_str().unwrap(),
        ])
        .write_stdin(diff.as_str())
        .output()
        .unwrap();
    assert_eq!(fail_out.status.code(), Some(1));
    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt_path).unwrap()).unwrap();
    assert_eq!(receipt["verdict"].as_str(), Some("fail"));

    // Even under --fail-on never, --fail-on-truncated fails closed (exit 1)
    // and the receipt still records "fail".
    let never_receipt_path = dir.path().join("receipt-never.json");
    let never_out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--no-config",
            "--fail-on",
            "never",
            "--fail-on-truncated",
            "--receipt",
            never_receipt_path.to_str().unwrap(),
        ])
        .write_stdin(diff.as_str())
        .output()
        .unwrap();
    assert_eq!(never_out.status.code(), Some(1));
    let never_receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&never_receipt_path).unwrap()).unwrap();
    assert_eq!(never_receipt["verdict"].as_str(), Some("fail"));

    // A normal non-truncated diff still passes with --fail-on-truncated.
    let clean_diff = "diff --git a/tests/test_ok.py b/tests/test_ok.py\n\
index 1111111..2222222 100644\n\
--- a/tests/test_ok.py\n\
+++ b/tests/test_ok.py\n\
@@ -1,1 +1,2 @@\n\
 def test_ok():\n\
+    assert 1 == 1\n";
    let clean_out = Command::cargo_bin("testwash")
        .unwrap()
        .args(["--no-config", "--fail-on", "error", "--fail-on-truncated"])
        .write_stdin(clean_diff)
        .output()
        .unwrap();
    assert_eq!(clean_out.status.code(), Some(0));
}

#[test]
fn cli_policy_base_enforces_monotonic_tightening_and_binds_receipt() {
    let dir = tempdir().unwrap();
    let base_path = dir.path().join("org-base.toml");
    let weak_path = dir.path().join("repo-weak.toml");
    let tight_path = dir.path().join("repo-tight.toml");
    let receipt_path = dir.path().join("receipt.json");

    fs::write(
        &base_path,
        "profile = \"standard\"\nfail_on = \"error\"\n[rules]\n\"rust/added-ignore\" = \"error\"\n",
    )
    .unwrap();
    fs::write(
        &weak_path,
        "profile = \"fast\"\nfail_on = \"error\"\nignore = [\"tests/flaky/**\"]\n[rules]\n\"rust/added-ignore\" = \"warn\"\n",
    )
    .unwrap();
    fs::write(
        &tight_path,
        "profile = \"strict\"\nfail_on = \"warning\"\n[rules]\n\"rust/added-ignore\" = \"error\"\n",
    )
    .unwrap();

    // Weakening repo config fails closed with exit 2 and names every violation.
    let weak_out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--policy-base",
            base_path.to_str().unwrap(),
            "--config",
            weak_path.to_str().unwrap(),
        ])
        .write_stdin("")
        .output()
        .unwrap();
    assert_eq!(weak_out.status.code(), Some(2));
    let stderr = String::from_utf8(weak_out.stderr).unwrap();
    assert!(stderr.contains("profile weakened"));
    assert!(stderr.contains("ignore pattern `tests/flaky/**`"));
    assert!(stderr.contains("rule `rust/added-ignore` weakened"));

    // Weakening via CLI flag (--fail-on never) is also rejected with exit 2.
    let cli_weak = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--policy-base",
            base_path.to_str().unwrap(),
            "--config",
            tight_path.to_str().unwrap(),
            "--fail-on",
            "never",
        ])
        .write_stdin("")
        .output()
        .unwrap();
    assert_eq!(cli_weak.status.code(), Some(2));

    // Tightening repo config succeeds and binds policy_base_sha256 + binary_sha256 into receipt.
    let ok_out = Command::cargo_bin("testwash")
        .unwrap()
        .args([
            "--policy-base",
            base_path.to_str().unwrap(),
            "--config",
            tight_path.to_str().unwrap(),
            "--receipt",
            receipt_path.to_str().unwrap(),
            "--receipt-bind-binary",
        ])
        .write_stdin("")
        .output()
        .unwrap();
    assert_eq!(ok_out.status.code(), Some(0));

    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt_path).unwrap()).unwrap();
    let expected_base_sha = testwash::receipt::sha256_hex(&fs::read(&base_path).unwrap());
    assert_eq!(
        receipt["policy_base_sha256"].as_str(),
        Some(expected_base_sha.as_str())
    );
    let bin_sha = receipt["binary_sha256"].as_str().unwrap();
    assert_eq!(bin_sha.len(), 64);
    assert!(bin_sha.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn all_example_config_presets_load_and_validate() {
    let dir = std::path::Path::new("examples/configs");
    let mut count = 0;
    for entry in fs::read_dir(dir).expect("examples/configs directory should exist") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("toml") {
            testwash::config::Config::from_file(&path).unwrap_or_else(|e| {
                panic!("preset `{}` failed to validate: {e:#}", path.display())
            });
            count += 1;
        }
    }
    assert!(
        count >= 10,
        "expected >=10 example config presets, found {count}"
    );
}
