/// Built-in offline unified diff showcasing real test-weakening patterns across
/// Rust, Python, and TypeScript alongside one honest, clean fix.
///
/// Used by `testwash --demo` so first-time users can see findings in ~10 ms
/// with no git repo, network, or setup required.
pub const DEMO_DIFF: &str = r#"diff --git a/src/auth.rs b/src/auth.rs
index 1111111..2222222 100644
--- a/src/auth.rs
+++ b/src/auth.rs
@@ -40,6 +40,7 @@
 #[test]
+#[ignore]
 fn rejects_expired_token() {
-    assert_eq!(verify_token(expired), Err(AuthError::Expired));
+    assert!(verify_token(expired).is_err());
 }
diff --git a/tests/test_billing.py b/tests/test_billing.py
index 1111111..2222222 100644
--- a/tests/test_billing.py
+++ b/tests/test_billing.py
@@ -15,4 +15,5 @@
+@pytest.mark.skipif(sys.platform == "win32", reason="unix permissions")
 def test_refund_exact_amount():
-    assert refund_amount == 100
+    assert refund_amount
diff --git a/src/api.test.ts b/src/api.test.ts
index 1111111..2222222 100644
--- a/src/api.test.ts
+++ b/src/api.test.ts
@@ -8,4 +8,5 @@
+// @ts-ignore
-it("returns HTTP 200 for valid session", () => {
+it.skip("returns HTTP 200 for valid session", () => {
-  expect(res.status).toBe(200);
+  expect(res.status).toBeDefined();
 });
diff --git a/src/math.rs b/src/math.rs
index 1111111..2222222 100644
--- a/src/math.rs
+++ b/src/math.rs
@@ -1,4 +1,4 @@
 #[test]
 fn adds_two_numbers() {
-    assert_eq!(add(2, 2), 5);
+    assert_eq!(add(2, 2), 4);
 }
"#;

#[cfg(test)]
mod tests {
    use super::DEMO_DIFF;
    use crate::analyze_diff;
    use crate::output::{render, OutputFormat};

    #[test]
    fn demo_diff_produces_valid_outputs_across_formats() {
        let report = analyze_diff(DEMO_DIFF).expect("analyze demo diff");
        assert!(
            !report.findings.is_empty(),
            "demo diff must showcase at least one finding"
        );

        let text = render(&report, OutputFormat::Text).expect("text render");
        assert!(!text.trim().is_empty());

        let json_str = render(&report, OutputFormat::Json).expect("json render");
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("valid json");
        let arr = parsed["findings"].as_array().expect("findings array");
        assert_eq!(arr.len(), report.findings.len());

        let md = render(&report, OutputFormat::Markdown).expect("markdown render");
        assert!(md.contains('|'), "markdown output should include a table");

        let hook = render(&report, OutputFormat::Hook).expect("hook render");
        assert!(!hook.trim().is_empty());
        assert_eq!(hook.lines().count(), 1, "hook output must stay single-line");
    }
}
