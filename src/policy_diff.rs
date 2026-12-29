use std::collections::{BTreeMap, BTreeSet};

use crate::diff::{FileDiff, LineKind};
use crate::model::{Finding, Language, Severity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Root,
    Languages,
    Rules,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KeyValue {
    key: String,
    value: String,
    line: usize,
}

fn is_testwash_toml(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    filename == "testwash.toml"
}

fn strip_toml_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' && q == b'"' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'#' => return line[..i].trim(),
            _ => {}
        }
    }
    line.trim()
}

fn parse_section(code: &str) -> Option<Section> {
    let inner = code.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.starts_with('[') {
        return Some(Section::Other);
    }
    Some(match inner {
        "languages" => Section::Languages,
        "rules" => Section::Rules,
        _ => Section::Other,
    })
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn extract_quoted_strings(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' || chars[i] == '\'' {
            let quote = chars[i];
            i += 1;
            let mut buf = String::new();
            while i < chars.len() {
                if chars[i] == '\\' && quote == '"' && i + 1 < chars.len() {
                    buf.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                buf.push(chars[i]);
                i += 1;
            }
            if !buf.is_empty() {
                out.push(buf);
            }
            continue;
        }
        i += 1;
    }
    out
}

fn parse_toml_usize(val: &str) -> Option<usize> {
    let cleaned: String = val.trim().chars().filter(|&c| c != '_').collect();
    cleaned.parse::<usize>().ok()
}

fn route_dotted_key(section: Section, raw_key: &str) -> (Section, String) {
    if section == Section::Root {
        if let Some(rest) = raw_key.strip_prefix("languages.") {
            return (Section::Languages, unquote(rest));
        }
        if let Some(rest) = raw_key.strip_prefix("rules.") {
            return (Section::Rules, unquote(rest));
        }
    }
    (section, raw_key.to_string())
}

fn parse_kv(code: &str, line: usize) -> Option<KeyValue> {
    // Split on first `=` outside quotes.
    let bytes = code.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut eq_idx = None;
    for (i, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' && q == b'"' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'=' => {
                eq_idx = Some(i);
                break;
            }
            _ => {}
        }
    }
    let idx = eq_idx?;
    let key = unquote(&code[..idx]);
    let value = code[idx + 1..].trim().to_string();
    if key.is_empty() {
        return None;
    }
    Some(KeyValue { key, value, line })
}

fn profile_rank(val: &str) -> Option<u8> {
    match unquote(val).to_ascii_lowercase().as_str() {
        "fast" => Some(0),
        "standard" => Some(1),
        "strict" => Some(2),
        _ => None,
    }
}

fn fail_on_rank(val: &str) -> Option<u8> {
    match unquote(val).to_ascii_lowercase().as_str() {
        "never" | "none" => Some(0),
        "error" => Some(1),
        "warning" | "warn" => Some(2),
        _ => None,
    }
}

fn rule_mode_rank(val: &str) -> Option<u8> {
    match unquote(val).to_ascii_lowercase().as_str() {
        "off" => Some(0),
        "warning" | "warn" => Some(1),
        "error" => Some(2),
        _ => None,
    }
}

fn make_finding(path: &str, line: usize, message: String, evidence: &str) -> Finding {
    Finding {
        rule_id: "diff/policy-weakened".to_string(),
        severity: Severity::Error,
        language: Language::Yaml,
        file: path.to_string(),
        line,
        message,
        evidence: evidence.trim().to_string(),
    }
}

/// Analyze a `testwash.toml` file diff semantically and flag changes that loosen checks.
///
/// Formatting changes, comment edits, tightening edits (e.g. `warn -> error`, lowering
/// `max_errors`, setting `allow_inline_comments = false`), and removing `ignore` entries
/// deliberately produce zero `diff/policy-weakened` findings.
pub fn analyze_file(file: &FileDiff) -> Vec<Finding> {
    let path = file.path();
    if !is_testwash_toml(path) {
        return Vec::new();
    }

    let mut removed_root: BTreeMap<String, KeyValue> = BTreeMap::new();
    let mut added_root: BTreeMap<String, KeyValue> = BTreeMap::new();
    let mut removed_rules: BTreeMap<String, KeyValue> = BTreeMap::new();
    let mut added_rules: BTreeMap<String, KeyValue> = BTreeMap::new();
    let mut removed_langs: BTreeMap<String, KeyValue> = BTreeMap::new();
    let mut added_langs: BTreeMap<String, KeyValue> = BTreeMap::new();
    let mut removed_ignores: BTreeSet<String> = BTreeSet::new();
    let mut added_ignores: Vec<(String, usize, String)> = Vec::new();
    let mut context_strict = false;

    for hunk in &file.hunks {
        let mut section = Section::Root;
        let mut in_ignore_array = false;
        for dl in &hunk.lines {
            let code = strip_toml_comment(&dl.content);
            if code.is_empty() {
                continue;
            }
            if let Some(sec) = parse_section(code) {
                section = sec;
                in_ignore_array = false;
                continue;
            }
            let line_no = dl.new_line.or(dl.old_line).unwrap_or(1);

            if in_ignore_array {
                if section == Section::Root {
                    for pat in extract_quoted_strings(code) {
                        match dl.kind {
                            LineKind::Removed => {
                                removed_ignores.insert(pat);
                            }
                            LineKind::Added => {
                                added_ignores.push((pat, line_no, code.to_string()));
                            }
                            LineKind::Context => {}
                        }
                    }
                }
                if code.contains(']') {
                    in_ignore_array = false;
                }
                continue;
            }

            let Some(kv) = parse_kv(code, line_no) else {
                continue;
            };

            if section == Section::Root && kv.key == "ignore" && kv.value.starts_with('[') {
                for pat in extract_quoted_strings(&kv.value) {
                    match dl.kind {
                        LineKind::Removed => {
                            removed_ignores.insert(pat);
                        }
                        LineKind::Added => {
                            added_ignores.push((pat, line_no, code.to_string()));
                        }
                        LineKind::Context => {}
                    }
                }
                if !kv.value.contains(']') {
                    in_ignore_array = true;
                }
                continue;
            }

            let (eff_section, eff_key) = route_dotted_key(section, &kv.key);
            let kv = KeyValue {
                key: eff_key,
                value: kv.value,
                line: kv.line,
            };

            match (eff_section, dl.kind) {
                (Section::Root, LineKind::Removed) => {
                    removed_root.insert(kv.key.clone(), kv);
                }
                (Section::Root, LineKind::Added) => {
                    added_root.insert(kv.key.clone(), kv);
                }
                (Section::Rules, LineKind::Removed) => {
                    removed_rules.insert(kv.key.clone(), kv);
                }
                (Section::Rules, LineKind::Added) => {
                    added_rules.insert(kv.key.clone(), kv);
                }
                (Section::Languages, LineKind::Removed) => {
                    removed_langs.insert(kv.key.clone(), kv);
                }
                (Section::Languages, LineKind::Added) => {
                    added_langs.insert(kv.key.clone(), kv);
                }
                (Section::Root, LineKind::Context)
                    if kv.key == "profile" && profile_rank(&kv.value) == Some(2) =>
                {
                    context_strict = true;
                }
                _ => {}
            }
        }
    }

    let mut findings = Vec::new();

    // 1. profile downgraded (strict -> standard/fast, standard -> fast, or deleted strict)
    if let Some(new_kv) = added_root.get("profile") {
        let old_rank = removed_root
            .get("profile")
            .and_then(|kv| profile_rank(&kv.value))
            .unwrap_or(1); // default is "standard"
        if let Some(new_rank) = profile_rank(&new_kv.value) {
            if new_rank < old_rank {
                findings.push(make_finding(
                    path,
                    new_kv.line,
                    format!(
                        "Policy `profile` was downgraded to `{}`",
                        unquote(&new_kv.value)
                    ),
                    &format!("profile = {}", new_kv.value),
                ));
            }
        }
    } else if let Some(old_kv) = removed_root.get("profile") {
        if profile_rank(&old_kv.value).is_some_and(|r| r > 1) {
            findings.push(make_finding(
                path,
                old_kv.line,
                format!(
                    "Policy `profile = \"{}\"` was removed (reverts to `standard`)",
                    unquote(&old_kv.value)
                ),
                &format!("profile = {}", old_kv.value),
            ));
        }
    }

    // 2. fail_on loosened (warning -> error/never, error -> never)
    if let Some(new_kv) = added_root.get("fail_on") {
        let old_rank = removed_root
            .get("fail_on")
            .and_then(|kv| fail_on_rank(&kv.value))
            .unwrap_or(2); // default is "warning"
        if let Some(new_rank) = fail_on_rank(&new_kv.value) {
            if new_rank < old_rank {
                findings.push(make_finding(
                    path,
                    new_kv.line,
                    format!(
                        "Policy `fail_on` was loosened to `{}`",
                        unquote(&new_kv.value)
                    ),
                    &format!("fail_on = {}", new_kv.value),
                ));
            }
        }
    }

    // 3. allow_inline_comments flipped false -> true, deleted false, or added true under strict
    let strict_in_diff = context_strict
        || added_root
            .get("profile")
            .or_else(|| removed_root.get("profile"))
            .is_some_and(|kv| profile_rank(&kv.value) == Some(2));
    match (
        removed_root.get("allow_inline_comments"),
        added_root.get("allow_inline_comments"),
    ) {
        (Some(old_kv), Some(new_kv)) if old_kv.value == "false" && new_kv.value == "true" => {
            findings.push(make_finding(
                path,
                new_kv.line,
                "Policy re-enabled `allow_inline_comments = true`".to_string(),
                "allow_inline_comments = true",
            ));
        }
        (Some(old_kv), None) if old_kv.value == "false" => {
            findings.push(make_finding(
                path,
                old_kv.line,
                "Policy removed `allow_inline_comments = false`".to_string(),
                "allow_inline_comments = false",
            ));
        }
        (None, Some(new_kv)) if new_kv.value == "true" && strict_in_diff => {
            findings.push(make_finding(
                path,
                new_kv.line,
                "Policy enabled `allow_inline_comments = true` under `strict` profile".to_string(),
                "allow_inline_comments = true",
            ));
        }
        _ => {}
    }

    // 4. max_errors / max_warnings raised or removed
    for key in ["max_errors", "max_warnings"] {
        match (removed_root.get(key), added_root.get(key)) {
            (Some(old_kv), Some(new_kv)) => {
                if let (Some(old_n), Some(new_n)) = (
                    parse_toml_usize(&old_kv.value),
                    parse_toml_usize(&new_kv.value),
                ) {
                    if new_n > old_n {
                        findings.push(make_finding(
                            path,
                            new_kv.line,
                            format!("Policy `{key}` threshold was raised from {old_n} to {new_n}"),
                            &format!("{key} = {new_n}"),
                        ));
                    }
                }
            }
            (Some(old_kv), None) => {
                findings.push(make_finding(
                    path,
                    old_kv.line,
                    format!("Policy `{key}` threshold ({}) was removed", old_kv.value),
                    &format!("{key} = {}", old_kv.value),
                ));
            }
            _ => {}
        }
    }

    // 5. [languages] disabled
    for (lang, new_kv) in &added_langs {
        let was_disabled = removed_langs
            .get(lang)
            .is_some_and(|kv| kv.value == "false");
        if new_kv.value == "false" && !was_disabled {
            findings.push(make_finding(
                path,
                new_kv.line,
                format!("Policy disabled language analyzer `{lang}`"),
                &format!("{lang} = false"),
            ));
        }
    }

    // 6. [rules] downgraded or turned off
    for (rule, new_kv) in &added_rules {
        let Some(new_rank) = rule_mode_rank(&new_kv.value) else {
            continue;
        };
        let old_rank = removed_rules
            .get(rule)
            .and_then(|kv| rule_mode_rank(&kv.value));
        let weakened = match old_rank {
            Some(old) => new_rank < old,
            None => new_rank == 0, // newly added `"..." = "off"`
        };
        if weakened {
            findings.push(make_finding(
                path,
                new_kv.line,
                format!(
                    "Policy weakened rule `{rule}` to `{}`",
                    unquote(&new_kv.value)
                ),
                &format!("\"{rule}\" = {}", new_kv.value),
            ));
        }
    }

    // 7. New `ignore` glob entries added
    for (pat, line_no, evidence) in added_ignores {
        if !removed_ignores.contains(&pat) {
            findings.push(make_finding(
                path,
                line_no,
                format!("Policy added `ignore` glob pattern `{pat}`"),
                &evidence,
            ));
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::parse_unified_diff;

    fn run(diff: &str) -> Vec<Finding> {
        let files = parse_unified_diff(diff);
        files.iter().flat_map(analyze_file).collect()
    }

    #[test]
    fn comment_and_whitespace_edits_stay_clean() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,3 +1,4 @@
+# Added explanation comment
 profile = \"standard\"
-fail_on = \"warning\" # old comment
+fail_on = \"warning\" # clearer comment
";
        assert!(run(diff).is_empty());
    }

    #[test]
    fn tightening_edits_stay_clean() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,8 +1,8 @@
-profile = \"standard\"
+profile = \"strict\"
-fail_on = \"error\"
+fail_on = \"warning\"
-allow_inline_comments = true
+allow_inline_comments = false
-max_warnings = 5
+max_warnings = 2
 [languages]
-python = false
+python = true
 [rules]
-\"rust/added-allow\" = \"off\"
+\"rust/added-allow\" = \"warning\"
";
        assert!(run(diff).is_empty());
    }

    #[test]
    fn flags_profile_fail_on_and_inline_comment_weakening() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,3 +1,3 @@
-profile = \"strict\"
+profile = \"fast\"
-fail_on = \"warning\"
+fail_on = \"never\"
-allow_inline_comments = false
+allow_inline_comments = true
";
        let findings = run(diff);
        assert_eq!(findings.len(), 3, "got: {findings:?}");
        assert!(findings.iter().all(|f| f.rule_id == "diff/policy-weakened"));
        assert!(findings.iter().all(|f| f.severity == Severity::Error));
    }

    #[test]
    fn flags_raised_or_removed_thresholds() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,2 +1,1 @@
-max_errors = 0
+max_errors = 3
-max_warnings = 2
";
        let findings = run(diff);
        assert_eq!(findings.len(), 2, "got: {findings:?}");
        assert!(findings[0].message.contains("max_errors"));
        assert!(findings[1].message.contains("max_warnings"));
    }

    #[test]
    fn flags_disabled_language_weakened_rule_and_added_ignore() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,6 +1,10 @@
 ignore = [
+  \"legacy/**\",
 ]
 [languages]
-rust = true
+rust = false
 [rules]
+\"python/broad-except\" = \"off\"
-\"rust/added-allow\" = \"error\"
+\"rust/added-allow\" = \"warning\"
";
        let findings = run(diff);
        assert_eq!(findings.len(), 4, "got: {findings:?}");
    }

    #[test]
    fn removing_ignore_glob_stays_clean() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,3 +1,2 @@
 ignore = [
-  \"legacy/**\",
 ]
";
        assert!(run(diff).is_empty());
    }

    #[test]
    fn flags_dotted_keys_deleted_strict_and_numeric_underscores() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,4 +1,4 @@
-profile = \"strict\"
-allow_inline_comments = false
-max_errors = 10
+max_errors = 1_000
+languages.rust = false
+rules.\"python/broad-except\" = \"off\"
";
        let findings = run(diff);
        assert_eq!(findings.len(), 5, "got: {findings:?}");
        assert!(findings.iter().any(|f| f.message.contains("strict")));
        assert!(findings
            .iter()
            .any(|f| f.message.contains("allow_inline_comments")));
        assert!(findings.iter().any(|f| f.message.contains("10 to 1000")));
        assert!(findings.iter().any(|f| f.message.contains("rust")));
        assert!(findings
            .iter()
            .any(|f| f.message.contains("python/broad-except")));
    }

    #[test]
    fn flags_adding_inline_allow_under_strict_profile() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,1 +1,2 @@
 profile = \"strict\"
+allow_inline_comments = true
";
        let findings = run(diff);
        assert_eq!(findings.len(), 1, "got: {findings:?}");
        assert!(findings[0].message.contains("allow_inline_comments"));
    }

    #[test]
    fn reordering_keys_without_changing_values_stays_clean() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,2 +1,2 @@
-profile = \"strict\"
-max_errors = 0
+max_errors = 0
+profile = \"strict\"
";
        assert!(run(diff).is_empty());
    }

    #[test]
    fn flags_multiline_ignore_glob_addition() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,3 +1,5 @@
 ignore = [
   \"vendor/**\",
+  \"fixtures/**\",
+  \"generated/**\",
 ]
";
        let findings = run(diff);
        assert_eq!(findings.len(), 2, "got: {findings:?}");
    }

    #[test]
    fn flags_rule_downgrade_from_error_to_warn_and_warning() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,3 +1,3 @@
 [rules]
-\"rust/added-allow\" = \"error\"
+\"rust/added-allow\" = \"warn\"
-\"python/broad-except\" = \"error\"
+\"python/broad-except\" = \"warning\"
";
        let findings = run(diff);
        assert_eq!(findings.len(), 2, "got: {findings:?}");
    }

    #[test]
    fn comment_next_to_unchanged_strict_profile_stays_clean() {
        let diff = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,1 +1,2 @@
+# enforce strict checks across CI
 profile = \"strict\"
";
        assert!(run(diff).is_empty());
    }

    #[test]
    fn lowering_max_warnings_stays_clean_while_raising_or_deleting_flags() {
        let tightening = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,1 +1,1 @@
-max_warnings = 5
+max_warnings = 2
";
        assert!(run(tightening).is_empty());

        let raising = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,1 +1,1 @@
-max_warnings = 2
+max_warnings = 5
";
        assert_eq!(run(raising).len(), 1);

        let deleting = "\
diff --git a/testwash.toml b/testwash.toml
index 1111111..2222222 100644
--- a/testwash.toml
+++ b/testwash.toml
@@ -1,1 +1,0 @@
-max_warnings = 2
";
        assert_eq!(run(deleting).len(), 1);
    }

    #[test]
    fn deterministic_fuzz_corpus_never_panics_and_preserves_invariants() {
        let mut state: u64 = 0x5EED_CAFE_1234_5678;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let lines = [
            "profile = \"strict\"",
            "profile = \"standard\"",
            "profile = \"fast\"",
            "fail_on = \"never\"",
            "fail_on = \"warning\"",
            "allow_inline_comments = true",
            "allow_inline_comments = false",
            "max_errors = 0",
            "max_errors = 999",
            "max_warnings = 1_000",
            "ignore = [",
            "  \"legacy/**\",",
            "]",
            "[languages]",
            "rust = false",
            "[rules]",
            "\"python/broad-except\" = \"off\"",
            "languages.go = false",
            "# comment line",
            "",
            "malformed = [[[",
        ];
        for i in 0..120 {
            let mut diff = String::from(
                "diff --git a/testwash.toml b/testwash.toml\n--- a/testwash.toml\n+++ b/testwash.toml\n@@ -1,4 +1,4 @@\n",
            );
            let n = (next() % 8) + 1;
            for _ in 0..n {
                let prefix = match next() % 3 {
                    0 => '+',
                    1 => '-',
                    _ => ' ',
                };
                let line = lines[(next() as usize) % lines.len()];
                diff.push(prefix);
                diff.push_str(line);
                diff.push('\n');
            }
            let findings = run(&diff);
            for f in findings {
                assert!(
                    f.rule_id == "diff/policy-weakened" || f.rule_id == "diff/policy-modified",
                    "iter {i}: unexpected rule {}",
                    f.rule_id
                );
                assert!(!f.message.is_empty(), "iter {i}: empty message");
            }
        }
    }
}
