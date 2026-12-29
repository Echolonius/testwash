use std::collections::HashSet;

use anyhow::{Context, Result};
use tree_sitter::{Node, Parser};

use crate::analyzer::cases::{
    case_row, completion, list_cases, unmatched, CaseKind, CaseRows, Cases, UNSEEN,
};
use crate::analyzer::{
    build_hunk_side, cancel_unchanged, is_self_comparison, is_test_path, normalize_ws,
    top_level_args, touches_changed, FileAnalysis,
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
struct SwiftSkip {
    item: SwiftItem,
    severity: Severity,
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
            | "XCTUnwrap"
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

/// The attributes of a function or a type, each with its name.
fn attributes<'a>(node: Node<'a>, src: &'a [u8]) -> Vec<(&'a str, Node<'a>)> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for modifiers in node.children(&mut cursor) {
        if modifiers.kind() == "modifiers" {
            let mut mcur = modifiers.walk();
            for attribute in modifiers.children(&mut mcur) {
                if let Some(name) = attribute.named_child(0) {
                    if attribute.kind() == "attribute" {
                        out.push((node_text(name, src), attribute));
                    }
                }
            }
        }
    }
    out
}

/// The arguments of an attribute, each with its label.
fn attribute_args<'a>(attribute: Node<'a>, src: &'a [u8]) -> Vec<(Option<&'a str>, Node<'a>)> {
    let mut cursor = attribute.walk();
    let children: Vec<_> = attribute.children(&mut cursor).skip(2).collect();
    let is_colon = |at: usize| children.get(at).is_some_and(|n| n.kind() == ":");
    let mut out = Vec::new();
    for (at, child) in children.iter().enumerate() {
        if child.is_named() && !is_colon(at + 1) {
            let label = at.checked_sub(2).filter(|_| is_colon(at - 1));
            out.push((label.map(|at| node_text(children[at], src)), *child));
        }
    }
    out
}

/// The value of the argument `if:` of a call.
fn condition<'a>(call: Node<'_>, src: &'a [u8]) -> Option<&'a str> {
    let args = call.named_child(1)?.named_child(0)?;
    let mut cursor = args.walk();
    let arg = args.named_children(&mut cursor).find(|arg| {
        let label = arg.child_by_field_name("name");
        label.is_some_and(|label| node_text(label, src) == "if")
    })?;
    let value = arg.child_by_field_name("value")?;
    value.utf8_text(src).ok()
}

/// Whether `.disabled(...)` or `.enabled(if: ...)` of Swift Testing skips a test always (an
/// error) or on a condition (a warning).
fn skip_trait(node: Node<'_>, src: &[u8]) -> Option<Severity> {
    if node.kind() != "call_expression" {
        return None;
    }
    let (_, name) = node_text(node.child(0)?, src).rsplit_once('.')?;
    let always = match name {
        "disabled" => "true",
        "enabled" => "false",
        _ => return None,
    };
    match condition(node, src) {
        Some(value) if value == always => Some(Severity::Error),
        Some("true" | "false") => None,
        Some(_) => Some(Severity::Warning),
        // `.disabled("on CI") { await isCI() }`
        None if node_text(node, src).ends_with('}') => Some(Severity::Warning),
        None => (name == "disabled").then_some(Severity::Error),
    }
}

/// The lists of cases of `@Test(arguments: [1, 2])` or `@Test(arguments: [1, 2], ["a", "b"])`.
fn case_lists<'a>(test: Node<'a>, src: &'a [u8]) -> Vec<Node<'a>> {
    let args = attribute_args(test, src).into_iter();
    // A list has no label when its hunk starts inside it.
    let lists = args.skip_while(|(label, value)| {
        *label != Some("arguments") && value.kind() != "array_literal"
    });
    let mut out = Vec::new();
    for (_, mut list) in lists {
        // `zip([1, 2], ["a", "b"])` has as many cases as its first list, `[1, 2] as [Int8]` as its own.
        if list.kind() == "call_expression" && node_text(list, src).starts_with("zip(") {
            let first = list.named_child(1).and_then(|n| n.named_child(0));
            let first = first.and_then(|n| n.named_child(0));
            list = first.and_then(|n| n.named_child(0)).unwrap_or(list);
        }
        if list.kind() == "as_expression" {
            list = list.named_child(0).unwrap_or(list);
        }
        out.push(list);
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

/// `raw` with the brackets that its hunk cuts off, so that a list of cases shown in part is still
/// read as one. The rows stay the same.
fn completed(raw: &str) -> String {
    let (closing, opening) = unmatched(raw, "//");
    let mut head = String::new();
    // The grammar copes with a `}` that nothing opens.
    if closing.iter().any(|(_, bracket)| *bracket == ']') {
        for (_, bracket) in closing.iter().rev() {
            head.push_str(match bracket {
                '}' => "struct C {",
                ')' => "@Test(",
                _ => "[",
            });
        }
    }
    let tail = completion(raw, &opening, &format!("func {UNSEEN}() {{"));
    head + raw + &tail
}

/// What an assertion compares, the same for `XCTAssertEqual(a, b)` and `#expect(a == b)`. A check
/// of one value is on its `lhs` alone.
#[derive(PartialEq)]
struct Check {
    op: &'static str,
    lhs: String,
    rhs: String,
}

impl Check {
    fn of(assert: &SwiftAssert) -> Option<Check> {
        let short = assert.callee.rsplit('.').next()?;
        let inner = assert.norm.split_once('(')?.1.strip_suffix(')')?;
        let args = top_level_args(inner);
        let first = *args.first()?;
        let pair = |op| {
            Some(Check {
                op,
                lhs: first.to_string(),
                rhs: args.get(1)?.to_string(),
            })
        };
        let single = |op, value: &str| {
            Some(Check {
                op,
                lhs: value.to_string(),
                rhs: String::new(),
            })
        };
        match short {
            "XCTAssertEqual" => pair("=="),
            "XCTAssertNotEqual" => pair("!="),
            "XCTAssertIdentical" => pair("==="),
            "XCTAssertNotIdentical" => pair("!=="),
            "XCTAssertGreaterThan" => pair(">"),
            "XCTAssertGreaterThanOrEqual" => pair(">="),
            "XCTAssertLessThan" => pair("<"),
            "XCTAssertLessThanOrEqual" => pair("<="),
            "XCTAssertNil" => single("nil", first),
            "XCTAssertNotNil" | "XCTUnwrap" => single("not nil", first),
            "XCTAssertFalse" => single("true", &format!("!{first}")),
            "XCTAssert" | "XCTAssertTrue" | "#expect" | "#require" => {
                (!first.starts_with("throws:")).then(|| Check::of_condition(first))
            }
            _ => None,
        }
    }

    fn of_condition(condition: &str) -> Check {
        const OPERATORS: [&str; 8] = ["==", "!=", "===", "!==", ">", ">=", "<", "<="];
        let check = |op, lhs: &str, rhs: &str| Check {
            op,
            lhs: lhs.to_string(),
            rhs: rhs.to_string(),
        };
        let mut found = OPERATORS
            .iter()
            .filter_map(|op| Some((op, condition.split_once(&format!(" {op} "))?)));
        let is_joined = ["&&", "||", " ? "].iter().any(|op| condition.contains(op));
        match (found.next(), found.next()) {
            (Some((op, (lhs, rhs))), None)
                if !is_joined && !rhs.contains(&format!(" {op} ")) && is_balanced(lhs) =>
            {
                match (*op, rhs) {
                    ("==", "nil") => check("nil", lhs, ""),
                    ("!=", "nil") => check("not nil", lhs, ""),
                    _ => check(op, lhs, rhs),
                }
            }
            _ => check("true", condition, ""),
        }
    }

    /// Whether `added` is this check in another form, this equality with another value, or an
    /// equality of what was only unwrapped. `#require(x)` unwraps too.
    fn stays_as(&self, added: &Check) -> bool {
        self == added
            || (self.op == "not nil" && matches!(added.op, "true" | "==") && self.lhs == added.lhs)
            || (self.op == "==" && added.op == "==")
                && (self.lhs == added.lhs
                    || self.rhs == added.rhs
                    || (self.lhs == added.rhs && self.rhs == added.lhs))
    }
}

fn is_balanced(text: &str) -> bool {
    let (closing, opening) = unmatched(text, "//");
    closing.is_empty() && opening.is_empty()
}

#[derive(Default)]
struct SwiftSide {
    tests: Vec<SwiftItem>,
    /// Tests of which only the attribute changed, and functions shown without one. Git may take
    /// the `@Test` of a deleted test for the one of the next, which stays a test.
    annotated: Vec<SwiftItem>,
    plain: HashSet<String>,
    skips: Vec<SwiftSkip>,
    asserts: Vec<SwiftAssert>,
    cases: Cases,
}

impl SwiftSide {
    fn read(&mut self, parser: &mut Parser, raw: &str, line_map: &[(usize, bool)]) {
        let src = completed(raw);
        if let Some(tree) = parser.parse(&src, None) {
            self.walk(tree.root_node(), src.as_bytes(), line_map);
        }
    }

    fn walk(&mut self, node: Node<'_>, src: &[u8], line_map: &[(usize, bool)]) {
        let changed = |node: Node<'_>| {
            let (first, last) = (node.start_position().row, node.end_position().row);
            touches_changed(first, last, line_map, 0)
        };
        match node.kind() {
            "function_declaration" => self.add_function(node, src, line_map),
            "class_declaration" => self.add_traits(node, src, line_map),
            // `#expect(...)` is a macro for the grammar.
            "call_expression" | "macro_invocation" => {
                let raw = node_text(node, src);
                let callee = if node.kind() == "macro_invocation" {
                    raw.split('(').next().map(|name| name.trim().to_string())
                } else {
                    call_callee(node, src)
                };
                if let (Some(line), Some(callee)) = (changed(node), callee) {
                    let evidence = first_line(raw);
                    let norm = normalize_ws(raw);
                    if is_swift_skip_call(&callee) {
                        self.skips.push(SwiftSkip {
                            item: SwiftItem {
                                line,
                                evidence,
                                key: norm,
                            },
                            severity: Severity::Error,
                        });
                    } else if is_swift_assertion_call(&callee) {
                        self.asserts.push(SwiftAssert {
                            callee,
                            line,
                            evidence,
                            norm,
                        });
                    }
                }
            }
            _ => {}
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.walk(child, src, line_map);
        }
    }

    /// The traits of `@Test` and `@Suite` that skip, and an empty list of cases, which runs nothing.
    fn add_traits(&mut self, node: Node<'_>, src: &[u8], line_map: &[(usize, bool)]) {
        let name = function_name(node, src).unwrap_or_default();
        for (attribute, found) in attributes(node, src) {
            if !matches!(attribute, "Test" | "Suite") {
                continue;
            }
            let is_empty =
                |list: &Node<'_>| list.kind() == "array_literal" && list.named_child_count() == 0;
            let empty = case_lists(found, src).into_iter().filter(is_empty);
            let traits = attribute_args(found, src);
            let skips = traits
                .into_iter()
                .filter_map(|(_, value)| Some((value, skip_trait(value, src)?)))
                .chain(empty.map(|list| (list, Severity::Error)));
            for (value, severity) in skips {
                let (first, last, evidence) = case_row(value, src);
                if let Some(line) = touches_changed(first, last, line_map, 0) {
                    let key = format!("{severity:?} {name}");
                    self.skips.push(SwiftSkip {
                        item: SwiftItem {
                            line,
                            evidence,
                            key,
                        },
                        severity,
                    });
                }
            }
        }
    }

    fn add_cases(&mut self, name: &str, test: Node<'_>, src: &[u8], line_map: &[(usize, bool)]) {
        let lists = case_lists(test, src);
        if lists.is_empty() {
            let plain: CaseRows = vec![case_row(test, src)];
            self.cases
                .add(name, (CaseKind::PlainTest, plain), line_map, 0);
        }
        for list in lists {
            let cases = list_cases(list, list.kind() == "array_literal", src);
            self.cases.add(name, cases, line_map, 0);
        }
    }

    fn add_function(&mut self, node: Node<'_>, src: &[u8], line_map: &[(usize, bool)]) {
        self.add_traits(node, src, line_map);
        let Some(name) = function_name(node, src) else {
            return;
        };
        let attributes = attributes(node, src);
        let test = attributes.iter().find(|(name, _)| *name == "Test");
        self.cases.methods.insert(name.clone());
        if let Some((_, test)) = test {
            self.add_cases(&name, *test, src, line_map);
        }
        if name == UNSEEN {
            return;
        }
        if test.is_none() && !name.starts_with("test") {
            self.plain.insert(name);
            return;
        }
        let row = node
            .child_by_field_name("name")
            .map_or(node.end_position().row, |n| n.start_position().row);
        let item = |line| SwiftItem {
            line,
            evidence: first_line(node_text(node, src)),
            key: name.clone(),
        };
        let attribute_row = test.map(|(_, test)| test.start_position().row);
        match touches_changed(row, row, line_map, 0) {
            Some(line) => self.tests.push(item(line)),
            None => {
                let line = attribute_row.and_then(|row| touches_changed(row, row, line_map, 0));
                self.annotated.extend(line.map(item));
            }
        }
    }
}

pub fn analyze(file: &FileDiff) -> Result<FileAnalysis> {
    let mut parser = new_parser()?;
    let path = file.path().to_string();
    let in_test_file = is_swift_test_file(&path);

    let mut rem = SwiftSide::default();
    let mut add = SwiftSide::default();
    if in_test_file {
        for hunk in &file.hunks {
            let (old_src, old_map) = build_hunk_side(&hunk.lines, LineKind::Removed, false);
            let (new_src, new_map) = build_hunk_side(&hunk.lines, LineKind::Added, false);
            rem.read(&mut parser, &old_src, &old_map);
            add.read(&mut parser, &new_src, &new_map);
        }
    }

    let mut findings = Vec::new();

    rem.annotated.retain(|t| add.plain.contains(&t.key));
    add.annotated.retain(|t| rem.plain.contains(&t.key));
    rem.tests.append(&mut rem.annotated);
    add.tests.append(&mut add.annotated);
    let (del_tests, add_tests_left) = cancel_unchanged(rem.tests, add.tests, |t| t.key.clone());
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

    findings.extend(rem.cases.lost_findings(
        add.cases,
        "swift/deleted-test",
        Language::Swift,
        &path,
        "Swift test function",
    ));

    let (_, new_skips) = cancel_unchanged(rem.skips, add.skips, |s| s.item.key.clone());
    for SwiftSkip { item, severity } in new_skips {
        findings.push(Finding {
            rule_id: "swift/added-skip".to_string(),
            severity,
            language: Language::Swift,
            file: path.clone(),
            line: item.line,
            message: format!("Added Swift test skip `{}`", item.evidence),
            evidence: item.evidence,
        });
    }

    let (rem_a_left, add_a_left) = cancel_unchanged(rem.asserts, add.asserts, |a| a.norm.clone());
    let mut added_checks: Vec<Check> = add_a_left
        .iter()
        .filter_map(Check::of)
        .filter(|check| !is_self_comparison(&check.lhs, &check.rhs))
        .collect();
    let out_added_asserts = add_a_left.iter().map(|a| a.norm.clone()).collect();
    let mut out_removed_asserts = Vec::new();

    if in_test_file {
        for rem in rem_a_left {
            let kept = Check::of(&rem)
                .and_then(|check| added_checks.iter().position(|added| check.stays_as(added)));
            if let Some(at) = kept {
                added_checks.swap_remove(at);
                continue;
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
    use crate::analyzer::{analyze_files, findings_of_hunk};
    use crate::diff::parse_unified_diff;

    const PATH: &str = "Tests/CalcTests.swift";

    #[test]
    fn a_trait_that_skips_a_test_is_flagged() {
        for (added, severity) in [
            (".disabled()", "Error"),
            (".disabled(\"flaky\")", "Error"),
            (".disabled(if: true)", "Error"),
            (".enabled(if: false)", "Error"),
            (".disabled(if: isCI)", "Warning"),
            ("ConditionTrait.enabled(if: isCI)", "Warning"),
            (".disabled(\"on CI\") { isCI }", "Warning"),
        ] {
            for (attribute, rest) in [
                ("Test", "func adds() {\n"),
                ("Suite", "struct CalcTests {\n"),
            ] {
                for args in [
                    added.to_string(),
                    format!("\"sums\", {added}, .tags(.slow)"),
                ] {
                    let hunk = format!("-@{attribute}\n+@{attribute}({args})\n {rest}");
                    assert_eq!(
                        findings_of_hunk(PATH, &hunk),
                        [format!("{severity} swift/added-skip {added}")],
                        "{hunk}"
                    );
                }
            }
        }
        let hunk = "-    @Test(.disabled(if: isCI))\n+    @Test(.disabled())\n     func adds() {\n";
        assert_eq!(
            findings_of_hunk(PATH, hunk),
            ["Error swift/added-skip .disabled()"]
        );
        let hunk =
            "-    @Test(arguments: [1, 2])\n+    @Test(arguments: [])\n     func adds(n: Int) {\n";
        assert_eq!(findings_of_hunk(PATH, hunk), ["Error swift/added-skip []"]);
    }

    #[test]
    fn a_trait_that_skips_nothing_more_is_clean() {
        for (old, new) in [
            ("(.disabled(\"flaky\"))", ""),
            ("(.disabled(\"flaky\"))", "(.disabled(\"see #12\"))"),
            ("(.disabled(if: isCI))", "(.enabled(if: !isCI))"),
            ("", "(.enabled(if: true))"),
            ("", "(.disabled(if: false))"),
            ("", "(.tags(.slow), .timeLimit(.minutes(1)))"),
        ] {
            let hunk = format!("-    @Test{old}\n+    @Test{new}\n     func adds() {{\n");
            assert_eq!(findings_of_hunk(PATH, &hunk), [""; 0], "{hunk}");
        }
    }

    #[test]
    fn a_function_that_stays_with_fewer_arguments_is_flagged() {
        for (old, new, lost) in [
            ("arguments: [1, 2, 3]", "arguments: [1, 3]", "2"),
            (
                "\"sums\", arguments: [(1, 2), (3, 4)]",
                "\"sums\", arguments: [(1, 2)]",
                "(3, 4)",
            ),
            (
                "arguments: [1, 2], [\"a\", \"b\"]",
                "arguments: [1, 2], [\"b\"]",
                "\"a\"",
            ),
            (
                "arguments: zip([1, 2], [\"a\", \"b\"])",
                "arguments: zip([1], [\"a\"])",
                "2",
            ),
            (
                "arguments: [1, 2] as [Int8]",
                "arguments: [1] as [Int8]",
                "2",
            ),
        ] {
            let hunk = format!("-    @Test({old})\n+    @Test({new})\n     func adds(n: Int) {{\n");
            assert_eq!(
                findings_of_hunk(PATH, &hunk),
                [format!("Error swift/deleted-test {lost}")],
                "{hunk}"
            );
        }
        for hunk in [
            // The hunk ends inside the list, starts inside it, or shows both ends.
            "     @Test(arguments: [\n-        1,\n         2,\n         3,\n",
            "         0,\n-        1,\n         2,\n     ])\n     func adds(n: Int) {\n",
            "     @Test(arguments: [\n-        1,\n         2,\n     ])\n     func adds(n: Int) {\n",
        ] {
            assert_eq!(
                findings_of_hunk(PATH, hunk),
                ["Error swift/deleted-test 1"],
                "{hunk}"
            );
        }
    }

    #[test]
    fn edited_and_moved_arguments_are_clean() {
        for (old, new) in [
            ("arguments: [1, 2]", "arguments: [1, 3]"),
            ("arguments: [1, 2]", "arguments: [2, 1, 3]"),
            ("arguments: [1, 2]", "arguments: Calc.samples"),
            ("arguments: [1, 2]", "arguments: 1...9"),
        ] {
            let hunk = format!("-    @Test({old})\n+    @Test({new})\n     func adds(n: Int) {{\n");
            assert_eq!(findings_of_hunk(PATH, &hunk), [""; 0], "{hunk}");
        }
    }

    #[test]
    fn a_removed_check_is_flagged() {
        for (line, check) in [
            ("let user = try XCTUnwrap(find())", "XCTUnwrap(find())"),
            ("let user = try #require(find())", "#require(find())"),
            ("#expect(add(1, 1) == 2)", "#expect(add(1, 1) == 2)"),
            (
                "#expect(throws: CalcError.self) { try add() }",
                "#expect(throws: CalcError.self) { try add() }",
            ),
        ] {
            let hunk = format!("     func testAdds() throws {{\n-        {line}\n         run()\n");
            assert_eq!(
                findings_of_hunk(PATH, &hunk),
                [format!("Error swift/assertion-weakened {check}")]
            );
        }
        for (old, new) in [
            ("XCTUnwrap(find())", "XCTUnwrap(other())"),
            ("XCTAssertEqual(add(), 2)", "XCTAssertNotNil(add())"),
            ("XCTAssertEqual(add(), 2)", "XCTAssertEqual(add(), add())"),
            ("#expect(add() == 2)", "#expect(add() != 3)"),
            ("#expect(add() == 2)", "#expect(add() >= 2)"),
            ("#expect(a == 1 && b == 2)", "#expect(a == 1)"),
        ] {
            let hunk =
                format!("     func testAdds() {{\n-        {old}\n+        {new}\n     }}\n");
            assert_eq!(
                findings_of_hunk(PATH, &hunk),
                [format!("Error swift/assertion-weakened {old}")],
                "{hunk}"
            );
        }
    }

    #[test]
    fn a_check_in_another_form_is_clean() {
        for (old, new) in [
            ("#expect(add() == 2)", "#expect(add() == 3)"),
            ("#expect(add() == 2)", "#expect(2 == add(), \"sum\")"),
            ("XCTAssertEqual(add(1, 1), 2)", "#expect(add(1, 1) == 2)"),
            ("XCTAssertNotEqual(a, b)", "#expect(a != b)"),
            ("XCTAssertGreaterThan(a, b)", "#expect(a > b)"),
            ("XCTAssertTrue(ok)", "#expect(ok)"),
            ("XCTAssertFalse(ok)", "#expect(!ok)"),
            ("XCTAssertNil(user)", "#expect(user == nil)"),
            ("XCTAssertNotNil(user)", "#expect(user != nil)"),
            ("XCTAssertNotNil(user)", "_ = try XCTUnwrap(user)"),
            ("let u = try XCTUnwrap(user)", "let u = try #require(user)"),
            ("XCTAssertNotNil(user)", "XCTAssertEqual(user, admin)"),
        ] {
            let hunk = format!(
                "     func testAdds() throws {{\n-        {old}\n+        {new}\n     }}\n"
            );
            assert_eq!(findings_of_hunk(PATH, &hunk), [""; 0], "{hunk}");
        }
    }

    #[test]
    fn only_the_deleted_test_of_two_neighbours_is_flagged() {
        // Git takes the first `@Test` for the one of `subs`.
        let hunk = "     @Test\n-    func adds() {\n-        run()\n-    }\n-\n-    @Test\n     func subs() {\n         run()\n     }\n";
        assert_eq!(
            findings_of_hunk(PATH, hunk),
            ["Error swift/deleted-test @Test"]
        );
        let hunk = "-    @Test\n     func adds() {\n         run()\n     }\n";
        assert_eq!(
            findings_of_hunk(PATH, hunk),
            ["Error swift/deleted-test @Test"]
        );
        let hunk = "     @Test\n     func adds() {\n-        prepare()\n         run()\n     }\n";
        assert_eq!(findings_of_hunk(PATH, hunk), [""; 0]);
    }

    #[test]
    fn a_deleted_test_is_found_wherever_its_hunk_starts_and_ends() {
        for (test, evidence) in [
            (
                "-    @Test(.disabled(\"flaky\"))\n-    func adds() {\n-        run()\n-    }\n",
                "@Test(.disabled(\"flaky\"))",
            ),
            (
                "-    func testAdds() async throws {\n-        run()\n-    }\n",
                "func testAdds() async throws {",
            ),
        ] {
            for before in ["", "         run()\n     }\n\n", "         }\n     }\n\n"] {
                for after in ["", " }\n", "\n     @Test\n     func subs() {\n"] {
                    let hunk = format!("{before}{test}{after}");
                    assert_eq!(
                        findings_of_hunk(PATH, &hunk),
                        [format!("Error swift/deleted-test {evidence}")],
                        "{hunk}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_test_that_moves_to_another_file_is_clean() {
        let moved = |to: &str, name: &str, check: &str| {
            let diff = format!(
                "\
diff --git a/{PATH} b/{PATH}
--- a/{PATH}
+++ b/{PATH}
@@ -3,8 +3,3 @@ final class CalcTests: XCTestCase {{
-    func testAdds() throws {{
-        let sum = try XCTUnwrap(add())
-        XCTAssertEqual(sum, 2)
-    }}
-
     func testSubs() {{
         run()
     }}
diff --git a/{to} b/{to}
new file mode 100644
--- /dev/null
+++ b/{to}
@@ -0,0 +1,6 @@
+final class SumTests: XCTestCase {{
+    func {name}() throws {{
+        let sum = {check}
+        XCTAssertEqual(sum, 2)
+    }}
+}}
"
            );
            let findings = analyze_files(&parse_unified_diff(&diff)).unwrap();
            let found = findings.into_iter().map(|f| (f.rule_id, f.evidence));
            found.collect::<Vec<_>>()
        };
        let test = (
            "swift/deleted-test".to_string(),
            "func testAdds() throws {".to_string(),
        );
        let unwrap = (
            "swift/assertion-weakened".to_string(),
            "XCTUnwrap(add())".to_string(),
        );
        let equal = (
            "swift/assertion-weakened".to_string(),
            "XCTAssertEqual(sum, 2)".to_string(),
        );
        let to = "Tests/SumTests.swift";
        assert!(moved(to, "testAdds", "try XCTUnwrap(add())").is_empty());
        assert_eq!(
            moved(to, "testAdds", "add()!"),
            std::slice::from_ref(&unwrap)
        );
        assert_eq!(
            moved(to, "testOther", "try XCTUnwrap(add())"),
            std::slice::from_ref(&test)
        );
        assert_eq!(
            moved("Sources/Sum.swift", "testAdds", "try XCTUnwrap(add())"),
            [test, unwrap, equal]
        );
    }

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
