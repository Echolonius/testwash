use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use crate::analyzer::{
    build_hunk_side, cancel_unchanged, is_self_comparison, is_test_path, normalize_ws,
    touches_changed, FileAnalysis,
};
use crate::diff::{FileDiff, LineKind};
use crate::model::{Finding, Language, Severity};

#[derive(Debug, Clone)]
struct RbItem {
    line: usize,
    evidence: String,
    key: String,
}

#[derive(Debug, Clone)]
struct RbAssert {
    callee: String,
    short_name: String,
    line: usize,
    evidence: String,
    norm: String,
}

fn new_parser() -> Result<Parser> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_ruby::LANGUAGE.into())
        .context("failed to load Ruby tree-sitter grammar")?;
    Ok(parser)
}

pub fn is_ruby_test_file(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    is_test_path(path)
        || lower.contains("/spec/")
        || lower.starts_with("spec/")
        || filename.ends_with("_test.rb")
        || filename.ends_with("_spec.rb")
}

fn is_assertion_method(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_equal"
            | "assert_not_equal"
            | "assert_nil"
            | "assert_not_nil"
            | "assert_raises"
            | "assert_includes"
            | "assert_match"
            | "assert_empty"
            | "assert_same"
            | "assert_kind_of"
            | "assert_instance_of"
            | "refute"
            | "refute_equal"
            | "refute_nil"
            | "refute_empty"
            | "refute_includes"
            | "flunk"
    )
}

fn is_literal_expr(s: &str) -> bool {
    let t = s.trim();
    matches!(t, "true" | "false" | "nil")
        || (t.starts_with('"') && t.ends_with('"'))
        || (t.starts_with('\'') && t.ends_with('\''))
        || t.starts_with(':')
        || t.parse::<f64>().is_ok()
}

fn rb_assert_expected_actual(norm: &str) -> Option<(&str, &str)> {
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

fn first_arg_text(node: Node<'_>, src: &[u8]) -> Option<String> {
    let args = node.child_by_field_name("arguments")?;
    let mut cursor = args.walk();
    for child in args.children(&mut cursor) {
        if child.is_named() {
            return child.utf8_text(src).ok().map(normalize_ws);
        }
    }
    None
}

/// Name of the test around `node`, or nothing when the hunk does not show it.
fn enclosing_test(node: Node<'_>, src: &[u8]) -> String {
    let mut cur = node.parent();
    while let Some(n) = cur {
        let name = match n.kind() {
            "method" => n.child_by_field_name("name"),
            "call" => n.child_by_field_name("method").filter(|m| {
                matches!(
                    m.utf8_text(src),
                    Ok("it" | "specify" | "example" | "test" | "scenario")
                )
            }),
            _ => None,
        };
        if let Some(name) = name {
            return first_arg_text(n, src)
                .or_else(|| name.utf8_text(src).ok().map(str::to_string))
                .unwrap_or_default();
        }
        cur = n.parent();
    }
    String::new()
}

/// A `skip` that stands alone, or a `pending` that is a statement: a variable is often named so.
fn is_bare_skip(node: Node<'_>, text: &str, line: &str) -> bool {
    let Some(parent) = node.parent().map(|p| p.kind()) else {
        return false;
    };
    match text {
        "skip" => !matches!(parent, "call" | "pair" | "keyword_argument"),
        "pending" => {
            matches!(
                parent,
                "program" | "body_statement" | "if_modifier" | "unless_modifier"
            ) && line.starts_with("pending")
        }
        _ => false,
    }
}

fn extract_side_items(
    parser: &mut Parser,
    raw_snippet: &str,
    line_map: &[(usize, bool)],
    tests: &mut Vec<RbItem>,
    skips: &mut Vec<RbItem>,
    asserts: &mut Vec<RbAssert>,
) {
    if raw_snippet.trim().is_empty() {
        return;
    }
    let snippet = format!("{raw_snippet}\n");
    let Some(tree) = parser.parse(&snippet, None) else {
        return;
    };
    let src = snippet.as_bytes();
    let lines: Vec<&str> = raw_snippet.lines().collect();
    let mut stack = vec![tree.root_node()];

    while let Some(node) = stack.pop() {
        let start_row = node.start_position().row;
        let end_row = node.end_position().row;
        match node.kind() {
            "comment" | "string" | "heredoc_body" | "regex" => continue,
            "method" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    if let Ok(name) = name_node.utf8_text(src) {
                        if name.starts_with("test_") {
                            if let Some(line_no) = touches_changed(
                                name_node.start_position().row,
                                name_node.end_position().row,
                                line_map,
                                0,
                            ) {
                                tests.push(RbItem {
                                    line: line_no,
                                    evidence: format!("def {name}"),
                                    key: name.to_string(),
                                });
                            }
                        }
                    }
                }
            }
            "call" => {
                let method_node = node.child_by_field_name("method");
                if let Some(method_node) = method_node {
                    if let Ok(method) = method_node.utf8_text(src) {
                        let m_line = touches_changed(
                            method_node.start_position().row,
                            method_node.end_position().row,
                            line_map,
                            0,
                        );
                        if matches!(
                            method,
                            "xit" | "xspecify" | "xexample" | "xdescribe" | "xcontext"
                        ) || matches!(method, "pending" | "skip")
                            && node.child_by_field_name("receiver").is_none()
                        {
                            if let Some(line_no) = m_line {
                                let arg = first_arg_text(node, src).unwrap_or_default();
                                let ev = lines.get(start_row).copied().unwrap_or(method).trim();
                                // Without a block the argument is a reason, which may change.
                                let is_call_in_test = matches!(method, "pending" | "skip")
                                    && node.child_by_field_name("block").is_none();
                                let key = if is_call_in_test {
                                    format!("{method}@{}", enclosing_test(node, src))
                                } else {
                                    format!("{method}({arg})")
                                };
                                skips.push(RbItem {
                                    line: line_no,
                                    evidence: ev.to_string(),
                                    key,
                                });
                                continue;
                            }
                        } else if matches!(method, "it" | "specify") {
                            let full_text = node.utf8_text(src).unwrap_or("");
                            let has_skip_kw = full_text.contains("skip:")
                                || full_text.contains(":skip =>")
                                || full_text.contains("pending:");
                            let header_line = lines.get(start_row).copied().unwrap_or("");
                            if has_skip_kw
                                && (header_line.contains("skip:")
                                    || header_line.contains(":skip =>")
                                    || header_line.contains("pending:"))
                            {
                                if let Some(line_no) = m_line {
                                    let arg = first_arg_text(node, src).unwrap_or_default();
                                    skips.push(RbItem {
                                        line: line_no,
                                        evidence: header_line.trim().to_string(),
                                        key: format!("{method}-skip({arg})"),
                                    });
                                }
                            } else if let Some(line_no) = m_line {
                                let arg = first_arg_text(node, src).unwrap_or_default();
                                let ev = header_line.trim();
                                tests.push(RbItem {
                                    line: line_no,
                                    evidence: ev.to_string(),
                                    key: format!("{method}({arg})"),
                                });
                            }
                        } else if is_assertion_method(method) {
                            if let Some(line_no) = touches_changed(start_row, end_row, line_map, 0)
                            {
                                let text = node.utf8_text(src).unwrap_or(method);
                                let norm = normalize_ws(text);
                                asserts.push(RbAssert {
                                    callee: method.to_string(),
                                    short_name: method.to_string(),
                                    line: line_no,
                                    evidence: norm.clone(),
                                    norm,
                                });
                                continue;
                            }
                        } else if matches!(method, "to" | "not_to" | "to_not") {
                            if let Ok(text) = node.utf8_text(src) {
                                if text.contains("expect(") {
                                    if let Some(line_no) =
                                        touches_changed(start_row, end_row, line_map, 0)
                                    {
                                        let norm = normalize_ws(text);
                                        asserts.push(RbAssert {
                                            callee: format!("expect().{method}"),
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
                }
            }
            "identifier" => {
                if let Ok(text) = node.utf8_text(src) {
                    let ev = lines.get(start_row).copied().unwrap_or(text).trim();
                    if is_bare_skip(node, text, ev) {
                        if let Some(line_no) = touches_changed(start_row, end_row, line_map, 0) {
                            skips.push(RbItem {
                                line: line_no,
                                evidence: ev.to_string(),
                                key: format!("{text}@{}", enclosing_test(node, src)),
                            });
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
    let in_test_file = is_ruby_test_file(&path);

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
                rule_id: "ruby/deleted-test".to_string(),
                severity: Severity::Error,
                language: Language::Ruby,
                file: path.clone(),
                line: item.line,
                message: format!("Deleted Ruby test `{}`", item.key),
                evidence: item.evidence,
            };
            (key, finding)
        })
        .collect();
    let out_added_tests = add_tests_left.into_iter().map(|i| i.key).collect();

    let (_, new_skips) = cancel_unchanged(rem_skips, add_skips, |i| i.key.clone());
    for item in new_skips {
        findings.push(Finding {
            rule_id: "ruby/added-skip".to_string(),
            severity: Severity::Error,
            language: Language::Ruby,
            file: path.clone(),
            line: item.line,
            message: format!("Added Ruby test skip `{}`", item.evidence),
            evidence: item.evidence,
        });
    }

    let (rem_a_left, add_a_left) = cancel_unchanged(rem_asserts, add_asserts, |a| a.norm.clone());
    let mut added_equal_parts: Vec<(String, String, String)> = add_a_left
        .iter()
        .filter_map(|a| {
            if matches!(
                a.short_name.as_str(),
                "assert_equal" | "assert_not_equal" | "refute_equal"
            ) {
                let (exp, act) = rb_assert_expected_actual(&a.norm)?;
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
                "assert_equal" | "assert_not_equal" | "refute_equal"
            ) {
                if let Some((exp, act)) = rb_assert_expected_actual(&rem.norm) {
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
                    rule_id: "ruby/assertion-weakened".to_string(),
                    severity: Severity::Error,
                    language: Language::Ruby,
                    file: path.clone(),
                    line: rem.line,
                    message: format!("Ruby test assertion `{}` was removed", rem.callee),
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

    const PATH: &str = "spec/user_spec.rb";

    #[test]
    fn rspec_and_minitest_skips_are_flagged() {
        for (hunk, evidence) in [
            ("+  xdescribe 'a' do\n   end\n", "xdescribe 'a' do"),
            ("+  xcontext 'a' do\n   end\n", "xcontext 'a' do"),
            ("+  xit 'a' do\n   end\n", "xit 'a' do"),
            ("   it 'a' do\n+    pending\n     run\n   end\n", "pending"),
            (
                "   it 'a' do\n+    pending 'later'\n     run\n   end\n",
                "pending 'later'",
            ),
            (
                "   def test_a\n+    skip('later')\n     run\n   end\n",
                "skip('later')",
            ),
            (
                "   def test_a\n+    skip if windows?\n     run\n   end\n",
                "skip if windows?",
            ),
        ] {
            assert_eq!(
                findings_of_hunk(PATH, hunk),
                [format!("Error ruby/added-skip {evidence}")]
            );
        }
    }

    #[test]
    fn a_new_reason_is_clean_and_a_moved_skip_is_not() {
        for (old, new) in [
            ("skip 'a'", "skip 'b'"),
            ("skip", "skip 'b'"),
            ("pending 'a'", "pending('b')"),
        ] {
            let hunk = format!("   def test_a\n-    {old}\n+    {new}\n     run\n   end\n");
            assert_eq!(findings_of_hunk(PATH, &hunk), [""; 0], "{hunk}");
        }
        let moved = "\
   it 'a' do
-    skip 'x'
     run
   end
   it 'b' do
+    skip 'x'
     run
   end
";
        assert_eq!(
            findings_of_hunk(PATH, moved),
            ["Error ruby/added-skip skip 'x'"]
        );
    }

    #[test]
    fn a_variable_named_pending_is_no_skip() {
        let hunk = "   it 'a' do\n+    pending = Order.pending\n+    check(pending, Order.skip(5))\n   end\n";
        assert_eq!(findings_of_hunk(PATH, hunk), [""; 0]);
    }

    #[test]
    fn a_multi_line_example_that_goes_is_a_deleted_test() {
        let hunk = "\
-  it 'rejects',
-     :slow do
-    run
-  end
   it 'accepts' do
";
        assert_eq!(
            findings_of_hunk(PATH, hunk),
            ["Error ruby/deleted-test it 'rejects',"]
        );
    }
}
