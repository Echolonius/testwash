use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use crate::analyzer::{
    build_hunk_side, cancel_unchanged, is_self_comparison, is_test_path, normalize_ws,
    touches_changed, FileAnalysis,
};
use crate::diff::{FileDiff, LineKind};
use crate::model::{Finding, Language, Severity};

#[derive(Debug, Clone)]
struct KotlinItem {
    line: usize,
    evidence: String,
    key: String,
}

#[derive(Debug, Clone)]
struct KotlinAssert {
    callee: String,
    line: usize,
    evidence: String,
    norm: String,
}

fn new_parser() -> Result<Parser> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .context("failed to load Kotlin tree-sitter grammar")?;
    Ok(parser)
}

pub fn is_kotlin_test_file(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    is_test_path(path)
        || lower.contains("/src/test/")
        || filename.ends_with("test.kt")
        || filename.ends_with("tests.kt")
        || filename.ends_with("spec.kt")
        || filename.ends_with("it.kt")
        || filename.ends_with("test.kts")
}

fn annotation_simple_name(raw: &str) -> &str {
    let no_at = raw.trim().strip_prefix('@').unwrap_or(raw.trim());
    let head = no_at.split('(').next().unwrap_or(no_at).trim();
    head.rsplit('.').next().unwrap_or(head)
}

fn is_test_annotation(name: &str) -> bool {
    matches!(
        annotation_simple_name(name),
        "Test" | "ParameterizedTest" | "RepeatedTest" | "TestFactory" | "TestTemplate"
    )
}

fn is_skip_annotation(name: &str) -> bool {
    matches!(annotation_simple_name(name), "Disabled" | "Ignore")
}

fn is_assertion_call(callee: &str) -> bool {
    let short = callee.rsplit('.').next().unwrap_or(callee);
    let prefix_ok = !callee.contains('.')
        || callee.ends_with(&format!("Assert.{short}"))
        || callee.ends_with(&format!("Assertions.{short}"))
        || callee.ends_with(&format!("assertk.{short}"));
    prefix_ok
        && matches!(
            short,
            "assertEquals"
                | "assertNotEquals"
                | "assertSame"
                | "assertNotSame"
                | "assertContentEquals"
                | "assertContains"
                | "assertThrows"
                | "assertDoesNotThrow"
                | "assertFails"
                | "assertFailsWith"
                | "assertTrue"
                | "assertFalse"
                | "assertNull"
                | "assertNotNull"
                | "assertThat"
                | "fail"
        )
}

fn node_text<'a>(node: Node<'a>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").trim().to_string()
}

fn find_func_name(node: Node<'_>, src: &[u8]) -> Option<String> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if matches!(child.kind(), "simple_identifier" | "identifier") {
            let txt = node_text(child, src).trim();
            if !txt.is_empty() {
                return Some(txt.to_string());
            }
        }
    }
    None
}

fn collect_annotations<'a>(node: Node<'a>, src: &'a [u8]) -> Vec<(String, Node<'a>)> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "modifiers" {
            let mut mcur = child.walk();
            for mchild in child.children(&mut mcur) {
                if mchild.kind() == "annotation" {
                    let raw = node_text(mchild, src).to_string();
                    out.push((raw, mchild));
                }
            }
        } else if child.kind() == "annotation" {
            out.push((node_text(child, src).to_string(), child));
        }
    }
    out
}

fn call_callee(node: Node<'_>, src: &[u8]) -> Option<String> {
    let mut cursor = node.walk();
    let first = node.children(&mut cursor).next()?;
    let raw = node_text(first, src).trim();
    if raw.is_empty() {
        None
    } else {
        Some(raw.to_string())
    }
}

fn walk_side(
    node: Node<'_>,
    src: &[u8],
    line_map: &[(usize, bool)],
    in_test_file: bool,
    tests: &mut Vec<KotlinItem>,
    skips: &mut Vec<KotlinItem>,
    asserts: &mut Vec<KotlinAssert>,
) {
    match node.kind() {
        "function_declaration" => {
            let anns = collect_annotations(node, src);
            let has_test = anns.iter().any(|(raw, _)| is_test_annotation(raw));
            if has_test {
                if let Some(line) = touches_changed(
                    node.start_position().row,
                    node.end_position().row,
                    line_map,
                    0,
                ) {
                    let name = find_func_name(node, src).unwrap_or_else(|| "test".to_string());
                    let evidence = first_line(node_text(node, src));
                    tests.push(KotlinItem {
                        line,
                        evidence,
                        key: name,
                    });
                }
            }
        }
        "annotation" => {
            let raw = node_text(node, src);
            if is_skip_annotation(raw) {
                if let Some(line) = touches_changed(
                    node.start_position().row,
                    node.end_position().row,
                    line_map,
                    0,
                ) {
                    skips.push(KotlinItem {
                        line,
                        evidence: first_line(raw),
                        key: normalize_ws(raw),
                    });
                }
            }
        }
        "call_expression" if in_test_file => {
            if let Some(callee) = call_callee(node, src) {
                if is_assertion_call(&callee) {
                    if let Some(line) = touches_changed(
                        node.start_position().row,
                        node.end_position().row,
                        line_map,
                        0,
                    ) {
                        let raw = node_text(node, src);
                        let norm = normalize_ws(raw);
                        asserts.push(KotlinAssert {
                            callee,
                            line,
                            evidence: first_line(raw),
                            norm,
                        });
                    }
                }
            }
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_side(child, src, line_map, in_test_file, tests, skips, asserts);
    }
}

fn binary_assert_parts(norm: &str) -> Option<(&str, &str)> {
    let open = norm.find('(')?;
    let close = norm.rfind(')')?;
    if close <= open {
        return None;
    }
    let inner = &norm[open + 1..close];
    let mut depth = 0usize;
    let mut parts = Vec::new();
    let mut start = 0usize;
    for (idx, ch) in inner.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(inner[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(inner[start..].trim());
    if parts.len() >= 2 {
        Some((parts[0], parts[1]))
    } else {
        None
    }
}

pub fn analyze(file: &FileDiff) -> Result<FileAnalysis> {
    let mut parser = new_parser()?;
    let path = file.path().to_string();
    let in_test_file = is_kotlin_test_file(&path);

    let mut rem_tests = Vec::new();
    let mut add_tests = Vec::new();
    let mut rem_skips = Vec::new();
    let mut add_skips = Vec::new();
    let mut rem_asserts = Vec::new();
    let mut add_asserts = Vec::new();

    for hunk in &file.hunks {
        let (old_src, old_map) = build_hunk_side(&hunk.lines, LineKind::Removed, false);
        let (new_src, new_map) = build_hunk_side(&hunk.lines, LineKind::Added, false);

        if let Some(tree) = parser.parse(&old_src, None) {
            walk_side(
                tree.root_node(),
                old_src.as_bytes(),
                &old_map,
                in_test_file,
                &mut rem_tests,
                &mut rem_skips,
                &mut rem_asserts,
            );
        }
        if let Some(tree) = parser.parse(&new_src, None) {
            walk_side(
                tree.root_node(),
                new_src.as_bytes(),
                &new_map,
                in_test_file,
                &mut add_tests,
                &mut add_skips,
                &mut add_asserts,
            );
        }
    }

    let mut findings = Vec::new();

    let (del_tests, add_tests_left) = cancel_unchanged(rem_tests, add_tests, |t| t.key.clone());
    let out_removed_tests = del_tests
        .into_iter()
        .map(|t| {
            let key = t.key.clone();
            let finding = Finding {
                rule_id: "kotlin/deleted-test".to_string(),
                severity: Severity::Error,
                language: Language::Kotlin,
                file: path.clone(),
                line: t.line,
                message: format!("Deleted Kotlin test function `{}`", t.key),
                evidence: t.evidence,
            };
            (key, finding)
        })
        .collect();
    let out_added_tests = add_tests_left.into_iter().map(|t| t.key).collect();

    let (_, new_skips) = cancel_unchanged(rem_skips, add_skips, |s| s.key.clone());
    for s in new_skips {
        findings.push(Finding {
            rule_id: "kotlin/added-skip".to_string(),
            severity: Severity::Error,
            language: Language::Kotlin,
            file: path.clone(),
            line: s.line,
            message: format!("Added Kotlin test skip `{}`", s.evidence),
            evidence: s.evidence,
        });
    }

    let (rem_a_left, add_a_left) = cancel_unchanged(rem_asserts, add_asserts, |a| a.norm.clone());
    let mut added_eq_sides: Vec<(String, String, String)> = add_a_left
        .iter()
        .filter_map(|a| {
            let short = a.callee.rsplit('.').next().unwrap_or(&a.callee);
            if short == "assertEquals" {
                let (exp, act) = binary_assert_parts(&a.norm)?;
                if is_self_comparison(exp, act) {
                    return None;
                }
                Some((short.to_string(), exp.to_string(), act.to_string()))
            } else {
                None
            }
        })
        .collect();
    let out_added_asserts = add_a_left.iter().map(|a| a.norm.clone()).collect();
    let mut out_removed_asserts = Vec::new();

    if in_test_file {
        for rem in rem_a_left {
            let short = rem.callee.rsplit('.').next().unwrap_or(&rem.callee);
            if short == "assertEquals" {
                if let Some((exp, act)) = binary_assert_parts(&rem.norm) {
                    if let Some(pos) = added_eq_sides
                        .iter()
                        .position(|(m, ae, aa)| m == short && (aa == act || ae == exp))
                    {
                        added_eq_sides.swap_remove(pos);
                        continue;
                    }
                }
            }
            out_removed_asserts.push((
                rem.norm.clone(),
                Finding {
                    rule_id: "kotlin/assertion-weakened".to_string(),
                    severity: Severity::Error,
                    language: Language::Kotlin,
                    file: path.clone(),
                    line: rem.line,
                    message: format!("Kotlin test assertion `{}` was removed", rem.callee),
                    evidence: rem.evidence,
                },
            ));
        }
    }

    Ok(FileAnalysis {
        findings,
        removed_tests: out_removed_tests,
        added_tests: out_added_tests,
        removed_asserts: out_removed_asserts,
        added_asserts: out_added_asserts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::parse_unified_diff;

    #[test]
    fn catches_deleted_skip_and_removed_assertion_in_kotlin_tests() {
        let diff = "\
diff --git a/src/test/kotlin/AuthTest.kt b/src/test/kotlin/AuthTest.kt
index 1111111..2222222 100644
--- a/src/test/kotlin/AuthTest.kt
+++ b/src/test/kotlin/AuthTest.kt
@@ -1,14 +1,11 @@
 class AuthTest {
+    @Ignore(\"flaky\")
     @Test
     fun rejectsBadToken() {
-        assertEquals(false, validate(\"bad\"))
     }
-    @Test
-    fun deletedCase() {
-        assertTrue(check())
-    }
 }
";
        let files = parse_unified_diff(diff);
        let res = analyze(&files[0]).unwrap();
        assert_eq!(
            res.findings
                .iter()
                .filter(|f| f.rule_id == "kotlin/added-skip")
                .count(),
            1,
            "expected 1 skip: {:?}",
            res.findings
        );
        assert_eq!(
            res.removed_tests.len(),
            1,
            "expected 1 deleted test: {:?}",
            res.removed_tests
        );
        assert_eq!(res.removed_tests[0].0, "deletedCase");
        assert!(
            res.removed_asserts
                .iter()
                .any(|(_, f)| f.rule_id == "kotlin/assertion-weakened"),
            "expected weakened assertion: {:?}",
            res.removed_asserts
        );
    }

    #[test]
    fn ignores_comments_strings_and_expected_value_updates() {
        let diff = "\
diff --git a/src/test/kotlin/MathTest.kt b/src/test/kotlin/MathTest.kt
index 1111111..2222222 100644
--- a/src/test/kotlin/MathTest.kt
+++ b/src/test/kotlin/MathTest.kt
@@ -1,6 +1,8 @@
 class MathTest {
     @Test
     fun adds() {
-        assertEquals(5, add(2, 2))
+        assertEquals(4, add(2, 2))
+        // @Ignore(\"not active\")
+        val msg = \"@Disabled assertEquals(1, 2)\"
     }
 }
";
        let files = parse_unified_diff(diff);
        let res = analyze(&files[0]).unwrap();
        assert!(res.findings.is_empty(), "got: {:?}", res.findings);
        assert!(res.removed_tests.is_empty(), "got: {:?}", res.removed_tests);
        assert!(
            res.removed_asserts.is_empty(),
            "got: {:?}",
            res.removed_asserts
        );
    }
}
