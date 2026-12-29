use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use crate::analyzer::{
    build_hunk_side, cancel_unchanged, is_self_comparison, is_test_path, normalize_ws,
    touches_changed, FileAnalysis,
};
use crate::diff::{FileDiff, LineKind};
use crate::model::{Finding, Language, Severity};

#[derive(Debug, Clone)]
struct PhpItem {
    line: usize,
    evidence: String,
    key: String,
}

#[derive(Debug, Clone)]
struct PhpAssert {
    callee: String,
    short_name: String,
    line: usize,
    evidence: String,
    norm: String,
}

fn new_parser() -> Result<Parser> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .context("failed to load PHP tree-sitter grammar")?;
    Ok(parser)
}

pub fn is_php_test_file(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    is_test_path(path) || filename.ends_with("test.php") || filename.ends_with("tests.php")
}

fn is_skip_method(name: &str) -> bool {
    matches!(name, "markTestSkipped" | "markTestIncomplete")
}

fn is_assertion_method(name: &str) -> bool {
    name.starts_with("assert") && name.len() > "assert".len() || name == "fail"
}

fn is_literal_expr(s: &str) -> bool {
    let t = s.trim();
    matches!(t, "true" | "false" | "null" | "TRUE" | "FALSE" | "NULL")
        || (t.starts_with('"') && t.ends_with('"'))
        || (t.starts_with('\'') && t.ends_with('\''))
        || t.parse::<f64>().is_ok()
}

fn php_assert_expected_actual(norm: &str) -> Option<(&str, &str)> {
    let (_, rest) = norm.split_once('(')?;
    let rest = rest.strip_suffix(')')?;
    let mut depth = 0usize;
    let mut commas = Vec::new();
    for (idx, ch) in rest.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => commas.push(idx),
            _ => {}
        }
    }
    if commas.is_empty() {
        return None;
    }
    let expected = rest[..commas[0]].trim();
    let actual_end = commas.get(1).copied().unwrap_or(rest.len());
    let actual = rest[commas[0] + 1..actual_end].trim();
    Some((expected, actual))
}

fn method_has_test_attr(node: Node<'_>, src: &[u8]) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "attribute_list" {
            if let Ok(text) = child.utf8_text(src) {
                if text.contains("Test") {
                    return true;
                }
            }
        }
    }
    false
}

fn extract_side_items(
    parser: &mut Parser,
    raw_snippet: &str,
    line_map: &[(usize, bool)],
    tests: &mut Vec<PhpItem>,
    skips: &mut Vec<PhpItem>,
    asserts: &mut Vec<PhpAssert>,
) {
    if raw_snippet.trim().is_empty() {
        return;
    }
    let has_class = raw_snippet
        .lines()
        .any(|l| l.trim_start().contains("class "));
    let has_fn = raw_snippet.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("public ")
            || t.starts_with("private ")
            || t.starts_with("protected ")
            || t.starts_with("function ")
            || t.starts_with("#[")
    });
    let (snippet, row_offset) = if has_class {
        (format!("<?php\n{raw_snippet}\n"), 1usize)
    } else if has_fn {
        (format!("<?php\nclass _Tw {{\n{raw_snippet}\n}}\n"), 2usize)
    } else {
        (
            format!("<?php\nclass _Tw {{\nfunction __tw__() {{\n{raw_snippet}\n}}\n}}\n"),
            3usize,
        )
    };

    let Some(tree) = parser.parse(&snippet, None) else {
        return;
    };
    let src = snippet.as_bytes();
    let mut stack = vec![tree.root_node()];

    while let Some(node) = stack.pop() {
        let start_row = node.start_position().row;
        let end_row = node.end_position().row;
        match node.kind() {
            "comment" | "string" | "encapsed_string" | "heredoc" | "nowdoc" => continue,
            "method_declaration" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    if let Ok(name) = name_node.utf8_text(src) {
                        if name.starts_with("test") || method_has_test_attr(node, src) {
                            if let Some(line_no) = touches_changed(
                                name_node.start_position().row,
                                name_node.end_position().row,
                                line_map,
                                row_offset,
                            ) {
                                tests.push(PhpItem {
                                    line: line_no,
                                    evidence: format!("function {name}()"),
                                    key: name.to_string(),
                                });
                            }
                        }
                    }
                }
            }
            "member_call_expression" | "scoped_call_expression" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    if let Ok(method) = name_node.utf8_text(src) {
                        if is_skip_method(method) {
                            if let Some(line_no) =
                                touches_changed(start_row, end_row, line_map, row_offset)
                            {
                                let text = node.utf8_text(src).unwrap_or(method);
                                let norm = normalize_ws(text);
                                skips.push(PhpItem {
                                    line: line_no,
                                    evidence: norm.clone(),
                                    key: method.to_string(),
                                });
                                continue;
                            }
                        } else if is_assertion_method(method) {
                            if let Some(line_no) =
                                touches_changed(start_row, end_row, line_map, row_offset)
                            {
                                let text = node.utf8_text(src).unwrap_or(method);
                                let norm = normalize_ws(text);
                                asserts.push(PhpAssert {
                                    callee: method.to_string(),
                                    short_name: method.to_string(),
                                    line: line_no,
                                    evidence: norm.clone(),
                                    norm,
                                });
                                continue;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            stack.push(child);
        }
    }
}

pub fn analyze(file: &FileDiff) -> Result<FileAnalysis> {
    let mut parser = new_parser()?;
    let path = file.path().to_string();
    let in_test_file = is_php_test_file(&path);

    let mut findings = Vec::new();
    let mut rem_tests = Vec::new();
    let mut add_tests = Vec::new();
    let mut rem_skips = Vec::new();
    let mut add_skips = Vec::new();
    let mut rem_asserts = Vec::new();
    let mut add_asserts = Vec::new();

    for hunk in &file.hunks {
        let (old_src, old_map) = build_hunk_side(&hunk.lines, LineKind::Removed, false);
        let (new_src, new_map) = build_hunk_side(&hunk.lines, LineKind::Added, false);
        extract_side_items(
            &mut parser,
            &old_src,
            &old_map,
            &mut rem_tests,
            &mut rem_skips,
            &mut rem_asserts,
        );
        extract_side_items(
            &mut parser,
            &new_src,
            &new_map,
            &mut add_tests,
            &mut add_skips,
            &mut add_asserts,
        );
    }

    let (del_tests, add_tests_left) = cancel_unchanged(rem_tests, add_tests, |i| i.key.clone());
    let out_removed_tests = del_tests
        .into_iter()
        .map(|item| {
            let key = item.key.clone();
            let finding = Finding {
                rule_id: "php/deleted-test".to_string(),
                severity: Severity::Error,
                language: Language::Php,
                file: path.clone(),
                line: item.line,
                message: format!("Deleted PHP test method `{}`", item.key),
                evidence: item.evidence,
            };
            (key, finding)
        })
        .collect();
    let out_added_tests = add_tests_left.into_iter().map(|i| i.key).collect();

    let (_, new_skips) = cancel_unchanged(rem_skips, add_skips, |i| i.key.clone());
    for item in new_skips {
        findings.push(Finding {
            rule_id: "php/added-skip".to_string(),
            severity: Severity::Error,
            language: Language::Php,
            file: path.clone(),
            line: item.line,
            message: format!("Added PHP test skip `{}`", item.evidence),
            evidence: item.evidence,
        });
    }

    let (rem_a_left, add_a_left) = cancel_unchanged(rem_asserts, add_asserts, |a| a.norm.clone());
    let mut added_equal_parts: Vec<(String, String, String)> = add_a_left
        .iter()
        .filter_map(|a| {
            if matches!(
                a.short_name.as_str(),
                "assertEquals" | "assertSame" | "assertNotEquals" | "assertNotSame"
            ) {
                let (exp, act) = php_assert_expected_actual(&a.norm)?;
                if is_self_comparison(exp, act) {
                    return None;
                }
                Some((a.short_name.clone(), exp.to_string(), act.to_string()))
            } else {
                None
            }
        })
        .collect();
    let out_added_asserts = add_a_left.iter().map(|a| a.norm.clone()).collect();
    let mut out_removed_asserts = Vec::new();

    if in_test_file {
        for rem in rem_a_left {
            if matches!(
                rem.short_name.as_str(),
                "assertEquals" | "assertSame" | "assertNotEquals" | "assertNotSame"
            ) {
                if let Some((exp, act)) = php_assert_expected_actual(&rem.norm) {
                    if let Some(pos) = added_equal_parts.iter().position(|(s, a_exp, a_act)| {
                        s == &rem.short_name
                            && (a_act == act || (!is_literal_expr(exp) && a_exp == exp))
                    }) {
                        added_equal_parts.swap_remove(pos);
                        continue;
                    }
                }
            }
            out_removed_asserts.push((
                rem.norm.clone(),
                Finding {
                    rule_id: "php/assertion-weakened".to_string(),
                    severity: Severity::Error,
                    language: Language::Php,
                    file: path.clone(),
                    line: rem.line,
                    message: format!("PHP test assertion `{}` was removed", rem.callee),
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
    use crate::analyzer::findings_of_hunk;

    const PATH: &str = "tests/CalcTest.php";

    #[test]
    fn pest_skips_are_flagged() {
        for (call, severity) in [
            ("->skip()", "Error"),
            ("->skip('later')", "Error"),
            ("->only()", "Error"),
            ("->todo()", "Error"),
            ("->skip($isWindows, 'posix')", "Warning"),
            ("->skipOnWindows()", "Warning"),
        ] {
            let hunk =
                format!("-it('adds', fn () => run());\n+it('adds', fn () => run()){call};\n");
            assert_eq!(
                findings_of_hunk(PATH, &hunk),
                [format!("{severity} php/added-skip {call}")]
            );
        }
        // The test starts above the hunk.
        let tail = "     run();\n-});\n+})->with('sums')->skip('later');\n \n";
        assert_eq!(
            findings_of_hunk(PATH, tail),
            ["Error php/added-skip })->with('sums')->skip('later');"]
        );
    }

    #[test]
    fn other_skips_and_new_reasons_are_clean() {
        for hunk in [
            "+$rows = $query->skip(5)->get();\n",
            "+$rows = collect($all)->skip(5);\n",
            "+$user = $request->only('name');\n",
            "+})->skip(5);\n",
            "+it('adds', fn () => run())->skip(false);\n",
            "+// it('adds', fn () => run())->skip();\n",
            "-it('adds', fn () => run())->skip('a');\n+it('adds', fn () => run())->skip('b');\n",
        ] {
            assert_eq!(findings_of_hunk(PATH, hunk), [""; 0], "{hunk}");
        }
    }

    #[test]
    fn phpunit_attributes_are_read() {
        let hunk = "\
     #[Test]
+    #[RequiresPhp('>= 9')]
-    #[DataProvider('sums')]
+    #[DataProvider('moreSums')]
     public function adds(int $a) {
     }
";
        assert_eq!(
            findings_of_hunk(PATH, hunk),
            ["Warning php/added-skip #[RequiresPhp('>= 9')]"]
        );
        let deleted = "\
-    #[Test]
-    #[DataProvider('sums')]
-    public function adds(int $a) {
-    }
     public function helper() {
     }
";
        assert_eq!(
            findings_of_hunk(PATH, deleted),
            ["Error php/deleted-test function adds()"]
        );
    }
}
