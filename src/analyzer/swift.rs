use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use crate::analyzer::{
    build_hunk_side, cancel_unchanged, is_self_comparison, is_test_path, normalize_ws,
    touches_changed, FileAnalysis,
};
use crate::diff::{FileDiff, LineKind};
use crate::model::{Finding, Language, Severity};

#[derive(Debug, Clone)]
struct SwiftItem {
    line: usize,
    evidence: String,
    key: String,
}

#[derive(Debug, Clone)]
struct SwiftAssert {
    callee: String,
    line: usize,
    evidence: String,
    norm: String,
}

fn new_parser() -> Result<Parser> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .context("failed to load Swift tree-sitter grammar")?;
    Ok(parser)
}

pub fn is_swift_test_file(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    is_test_path(path)
        || lower.contains("/tests/")
        || lower.starts_with("tests/")
        || filename.ends_with("test.swift")
        || filename.ends_with("tests.swift")
        || filename.ends_with("spec.swift")
}

fn node_text<'a>(node: Node<'a>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").trim().to_string()
}

fn is_swift_assertion_call(callee: &str) -> bool {
    let short = callee.rsplit('.').next().unwrap_or(callee);
    matches!(
        short,
        "XCTAssert"
            | "XCTAssertEqual"
            | "XCTAssertNotEqual"
            | "XCTAssertIdentical"
            | "XCTAssertNotIdentical"
            | "XCTAssertTrue"
            | "XCTAssertFalse"
            | "XCTAssertNil"
            | "XCTAssertNotNil"
            | "XCTAssertGreaterThan"
            | "XCTAssertGreaterThanOrEqual"
            | "XCTAssertLessThan"
            | "XCTAssertLessThanOrEqual"
            | "XCTAssertThrowsError"
            | "XCTAssertNoThrow"
            | "XCTFail"
            | "#expect"
            | "#require"
    )
}

fn is_swift_skip_call(callee: &str) -> bool {
    let short = callee.rsplit('.').next().unwrap_or(callee);
    matches!(
        short,
        "XCTSkip" | "XCTSkipIf" | "XCTSkipUnless" | "withKnownIssue"
    )
}

fn function_name(node: Node<'_>, src: &[u8]) -> Option<String> {
    if let Some(name_node) = node.child_by_field_name("name") {
        let txt = node_text(name_node, src).trim();
        if !txt.is_empty() {
            return Some(txt.to_string());
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "simple_identifier" {
            let txt = node_text(child, src).trim();
            if !txt.is_empty() {
                return Some(txt.to_string());
            }
        }
    }
    None
}

fn has_test_attribute(node: Node<'_>, src: &[u8]) -> bool {
    let text = node_text(node, src);
    let head = text.split('{').next().unwrap_or(text);
    head.contains("@Test")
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
    tests: &mut Vec<SwiftItem>,
    skips: &mut Vec<SwiftItem>,
    asserts: &mut Vec<SwiftAssert>,
) {
    match node.kind() {
        "function_declaration" => {
            if let Some(name) = function_name(node, src) {
                let is_test = name.starts_with("test") || has_test_attribute(node, src);
                if is_test && in_test_file {
                    if let Some(line) = touches_changed(
                        node.start_position().row,
                        node.end_position().row,
                        line_map,
                        0,
                    ) {
                        tests.push(SwiftItem {
                            line,
                            evidence: first_line(node_text(node, src)),
                            key: name,
                        });
                    }
                }
            }
        }
        "call_expression" if in_test_file => {
            if let Some(callee) = call_callee(node, src) {
                if is_swift_skip_call(&callee) {
                    if let Some(line) = touches_changed(
                        node.start_position().row,
                        node.end_position().row,
                        line_map,
                        0,
                    ) {
                        let raw = node_text(node, src);
                        skips.push(SwiftItem {
                            line,
                            evidence: first_line(raw),
                            key: normalize_ws(raw),
                        });
                    }
                } else if is_swift_assertion_call(&callee) {
                    if let Some(line) = touches_changed(
                        node.start_position().row,
                        node.end_position().row,
                        line_map,
                        0,
                    ) {
                        let raw = node_text(node, src);
                        asserts.push(SwiftAssert {
                            callee,
                            line,
                            evidence: first_line(raw),
                            norm: normalize_ws(raw),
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
    let in_test_file = is_swift_test_file(&path);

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
                rule_id: "swift/deleted-test".to_string(),
                severity: Severity::Error,
                language: Language::Swift,
                file: path.clone(),
                line: t.line,
                message: format!("Deleted Swift test function `{}`", t.key),
                evidence: t.evidence,
            };
            (key, finding)
        })
        .collect();
    let out_added_tests = add_tests_left.into_iter().map(|t| t.key).collect();

    let (_, new_skips) = cancel_unchanged(rem_skips, add_skips, |s| s.key.clone());
    for s in new_skips {
        findings.push(Finding {
            rule_id: "swift/added-skip".to_string(),
            severity: Severity::Error,
            language: Language::Swift,
            file: path.clone(),
            line: s.line,
            message: format!("Added Swift test skip `{}`", s.evidence),
            evidence: s.evidence,
        });
    }

    let (rem_a_left, add_a_left) = cancel_unchanged(rem_asserts, add_asserts, |a| a.norm.clone());
    let mut added_eq_sides: Vec<(String, String, String)> = add_a_left
        .iter()
        .filter_map(|a| {
            let short = a.callee.rsplit('.').next().unwrap_or(&a.callee);
            if short == "XCTAssertEqual" {
                let (lhs, rhs) = binary_assert_parts(&a.norm)?;
                if is_self_comparison(lhs, rhs) {
                    return None;
                }
                Some((short.to_string(), lhs.to_string(), rhs.to_string()))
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
            if short == "XCTAssertEqual" {
                if let Some((lhs, rhs)) = binary_assert_parts(&rem.norm) {
                    if let Some(pos) = added_eq_sides
                        .iter()
                        .position(|(m, al, ar)| m == short && (al == lhs || ar == rhs))
                    {
                        added_eq_sides.swap_remove(pos);
                        continue;
                    }
                }
            }
            out_removed_asserts.push((
                rem.norm.clone(),
                Finding {
                    rule_id: "swift/assertion-weakened".to_string(),
                    severity: Severity::Error,
                    language: Language::Swift,
                    file: path.clone(),
                    line: rem.line,
                    message: format!("Swift test assertion `{}` was removed", rem.callee),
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
    fn catches_deleted_skip_and_removed_assertion_in_swift_tests() {
        let diff = "\
diff --git a/Tests/AuthTests.swift b/Tests/AuthTests.swift
index 1111111..2222222 100644
--- a/Tests/AuthTests.swift
+++ b/Tests/AuthTests.swift
@@ -1,12 +1,9 @@
 final class AuthTests: XCTestCase {
     func testRejectsBadToken() throws {
+        try XCTSkip(\"needs simulator\")
-        XCTAssertEqual(validate(\"bad\"), false)
     }
-    func testDeletedCase() {
-        XCTAssertTrue(check())
-    }
 }
";
        let files = parse_unified_diff(diff);
        let res = analyze(&files[0]).unwrap();
        assert_eq!(
            res.findings
                .iter()
                .filter(|f| f.rule_id == "swift/added-skip")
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
        assert_eq!(res.removed_tests[0].0, "testDeletedCase");
        assert!(
            res.removed_asserts
                .iter()
                .any(|(_, f)| f.rule_id == "swift/assertion-weakened"),
            "expected weakened assertion: {:?}",
            res.removed_asserts
        );
    }

    #[test]
    fn ignores_comments_strings_and_expected_value_updates() {
        let diff = "\
diff --git a/Tests/MathTests.swift b/Tests/MathTests.swift
index 1111111..2222222 100644
--- a/Tests/MathTests.swift
+++ b/Tests/MathTests.swift
@@ -1,6 +1,8 @@
 final class MathTests: XCTestCase {
     func testAdds() {
-        XCTAssertEqual(add(2, 2), 5)
+        XCTAssertEqual(add(2, 2), 4)
+        // try XCTSkip(\"commented\")
+        let msg = \"XCTSkipIf(true) XCTAssertEqual(1, 2)\"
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
