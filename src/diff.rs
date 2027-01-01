use crate::analyzer::is_test_path;
use crate::model::Language;

const MAX_LINE_BYTES: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct Hunk {
    pub old_start: usize,
    pub new_start: usize,
    /// What git prints after the second `@@`: the last top-level line above the hunk.
    pub section: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone)]
pub struct FileDiff {
    pub old_path: String,
    pub new_path: String,
    pub renamed_from: Option<String>,
    pub is_deleted: bool,
    pub is_added: bool,
    pub is_binary: bool,
    pub hunks: Vec<Hunk>,
    /// 1-based line numbers in non-skipped files whose diff line exceeded `MAX_LINE_BYTES`.
    pub truncated_lines: Vec<usize>,
}

impl FileDiff {
    /// Returns the preferred display/lookup path for the file.
    pub fn path(&self) -> &str {
        if self.new_path != "/dev/null" && !self.new_path.is_empty() {
            &self.new_path
        } else {
            &self.old_path
        }
    }
}

/// Decode C-style escapes emitted by `git diff` when `core.quotepath` is enabled.
fn unescape_git_path(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'\\' => {
                    out.push(b'\\');
                    i += 2;
                }
                b'"' => {
                    out.push(b'"');
                    i += 2;
                }
                b't' => {
                    out.push(b'\t');
                    i += 2;
                }
                b'n' => {
                    out.push(b'\n');
                    i += 2;
                }
                b'r' => {
                    out.push(b'\r');
                    i += 2;
                }
                b'0'..=b'3'
                    if i + 3 < bytes.len()
                        && (b'0'..=b'7').contains(&bytes[i + 2])
                        && (b'0'..=b'7').contains(&bytes[i + 3]) =>
                {
                    let val = (bytes[i + 1] - b'0') * 64
                        + (bytes[i + 2] - b'0') * 8
                        + (bytes[i + 3] - b'0');
                    out.push(val);
                    i += 4;
                }
                other => {
                    out.push(b'\\');
                    out.push(other);
                    i += 2;
                }
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn strip_diff_prefix(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed == "/dev/null" {
        return "/dev/null".to_string();
    }
    let (unquoted, was_quoted) = match trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(inner) => (inner, true),
        None => (trimmed, false),
    };
    let decoded = if was_quoted {
        unescape_git_path(unquoted)
    } else {
        unquoted.to_string()
    };
    let normalized = decoded.replace('\\', "/");
    let without_ab = normalized
        .strip_prefix("a/")
        .or_else(|| normalized.strip_prefix("b/"))
        .unwrap_or(&normalized);
    without_ab
        .strip_prefix("./")
        .unwrap_or(without_ab)
        .to_string()
}

pub fn is_policy_path(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    filename == "testwash.toml"
        || filename == ".testwash-baseline.json"
        || filename == "testwash-baseline.json"
}

pub fn is_test_config_path(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    matches!(
        filename,
        "package.json"
            | "pytest.ini"
            | "pyproject.toml"
            | "setup.cfg"
            | "tox.ini"
            | "nextest.toml"
            | "build"
            | "build.bazel"
            | "pom.xml"
            | "makefile"
            | "gnumakefile"
            | "module.bazel"
            | "jenkinsfile"
    ) || filename.starts_with("vitest.config.")
        || filename.starts_with("jest.config.")
        || filename.ends_with(".gradle")
        || filename.ends_with(".gradle.kts")
        || filename.ends_with(".mk")
        || filename.ends_with(".bzl")
        || filename.ends_with(".nix")
        || filename.ends_with(".jenkinsfile")
        || crate::analyzer::ci::is_justfile_name(filename)
        || crate::analyzer::ci::is_taskfile_name(filename)
        || crate::analyzer::ci::is_teamcity_path(&lower)
}

pub fn is_snapshot_path(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    lower.ends_with(".snap")
}

pub fn is_test_harness_path(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    let in_test_dir = lower.starts_with("tests/")
        || lower.starts_with("test/")
        || lower.contains("/tests/")
        || lower.contains("/test/");
    matches!(
        filename,
        "conftest.py"
            | "spec_helper.rb"
            | "rails_helper.rb"
            | "test_helper.rb"
            | "testmain_test.go"
    ) || filename.starts_with("vitest.setup.")
        || filename.starts_with("jest.setup.")
        || filename.starts_with("setuptests.")
        || (in_test_dir && filename == "bootstrap.php")
        || lower.ends_with("tests/common/mod.rs")
}

fn should_skip_path(path: &str) -> bool {
    if is_policy_path(path)
        || is_test_config_path(path)
        || is_snapshot_path(path)
        || crate::analyzer::agent_config::is_agent_config_path(path)
    {
        return false;
    }
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    let is_lock_or_minified = matches!(
        filename,
        "cargo.lock" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock" | "uv.lock"
    ) || lower.ends_with(".min.js")
        || lower.ends_with(".min.mjs")
        || lower.ends_with(".bundle.js")
        || lower.contains("/node_modules/")
        || lower.starts_with("node_modules/");
    if is_lock_or_minified {
        return true;
    }
    // Never skip active test files nested under directories named `build/` or `dist/`.
    let in_build_or_dist = lower.starts_with("dist/")
        || lower.starts_with("build/")
        || lower.contains("/dist/")
        || lower.contains("/build/");
    if in_build_or_dist && !is_test_path(path) {
        return true;
    }
    let is_heuristic_test = is_test_path(path)
        && [
            ".kt", ".kts", ".swift", ".dart", ".scala", ".ex", ".exs", ".zig", ".lua", ".r", ".hs",
            ".t", ".pl", ".jl", ".clj", ".cljs", ".erl", ".ml", ".bats", ".groovy",
        ]
        .iter()
        .any(|ext| lower.ends_with(ext));
    if is_heuristic_test {
        return false;
    }
    Language::from_path(path).is_none()
}

fn parse_hunk_header(line: &str) -> Option<(usize, usize, usize, usize)> {
    // Format: @@ -old_start[,old_count] +new_start[,new_count] @@ ...
    let rest = line.strip_prefix("@@ ")?;
    let end = rest.find(" @@")?;
    let range_part = &rest[..end];
    let mut parts = range_part.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;

    let mut old_it = old_part.split(',');
    let old_start = old_it.next()?.parse::<usize>().ok()?;
    let old_count = old_it
        .next()
        .map(|s| s.parse::<usize>().ok())
        .unwrap_or(Some(1))?;

    let mut new_it = new_part.split(',');
    let new_start = new_it.next()?.parse::<usize>().ok()?;
    let new_count = new_it
        .next()
        .map(|s| s.parse::<usize>().ok())
        .unwrap_or(Some(1))?;

    Some((old_start, old_count, new_start, new_count))
}

fn scan_quoted_token(s: &str) -> Option<(&str, &str)> {
    if !s.starts_with('"') {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 1usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            let quoted = &s[..=i];
            let rest = &s[i + 1..];
            return Some((quoted, rest));
        }
        i += 1;
    }
    None
}

fn parse_diff_git_header(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("diff --git ")?;
    // Handle quoted paths (honoring escaped quotes/backslashes): `"a/my dir/foo.rs" "b/my dir/foo.rs"`
    if rest.starts_with('"') {
        let (a_raw, after_a) = scan_quoted_token(rest)?;
        let b_start = after_a.trim_start();
        let b_raw = if b_start.starts_with('"') {
            scan_quoted_token(b_start)?.0
        } else {
            b_start
        };
        return Some((strip_diff_prefix(a_raw), strip_diff_prefix(b_raw)));
    }
    // Handle unquoted paths with spaces (including paths containing literal ` b/`):
    // prefer a balanced `a/<p> b/<p>` split when present, otherwise use the last ` b/`.
    for (idx, _) in rest.match_indices(" b/") {
        let a = &rest[..idx];
        let b = &rest[idx + 1..];
        let ap = strip_diff_prefix(a);
        let bp = strip_diff_prefix(b);
        if ap == bp {
            return Some((ap, bp));
        }
    }
    if let Some(idx) = rest.rfind(" b/") {
        let a = &rest[..idx];
        let b = &rest[idx + 1..];
        return Some((strip_diff_prefix(a), strip_diff_prefix(b)));
    }
    let mut parts = rest.split_whitespace();
    let a = parts.next()?;
    let b = parts.next()?;
    Some((strip_diff_prefix(a), strip_diff_prefix(b)))
}

/// Parse unified diff text (e.g., `git diff` output) into structured [`FileDiff`] entries.
pub fn parse_unified_diff(input: &str) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = Vec::new();
    let mut current_file: Option<FileDiff> = None;
    let mut current_hunk: Option<Hunk> = None;
    let mut old_line: usize = 0;
    let mut new_line: usize = 0;
    let mut old_rem: usize = 0;
    let mut new_rem: usize = 0;

    let flush_hunk = |file: &mut Option<FileDiff>, hunk: &mut Option<Hunk>| {
        if let (Some(f), Some(h)) = (file.as_mut(), hunk.take()) {
            f.hunks.push(h);
        }
    };

    let flush_file =
        |files: &mut Vec<FileDiff>, file: &mut Option<FileDiff>, hunk: &mut Option<Hunk>| {
            flush_hunk(file, hunk);
            if let Some(f) = file.take() {
                files.push(f);
            }
        };

    for raw_line in input.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);

        let in_active_hunk = current_hunk.is_some() && (old_rem > 0 || new_rem > 0);

        if let Some((old_p, new_p)) = parse_diff_git_header(line) {
            flush_file(&mut files, &mut current_file, &mut current_hunk);
            old_rem = 0;
            new_rem = 0;
            current_file = Some(FileDiff {
                old_path: old_p,
                new_path: new_p,
                renamed_from: None,
                is_deleted: false,
                is_added: false,
                is_binary: false,
                hunks: Vec::new(),
                truncated_lines: Vec::new(),
            });
            continue;
        }

        if !in_active_hunk {
            if let Some(from) = line.strip_prefix("rename from ") {
                if let Some(f) = current_file.as_mut() {
                    let p = strip_diff_prefix(from);
                    f.old_path = p.clone();
                    f.renamed_from = Some(p);
                }
                continue;
            }

            if let Some(to) = line.strip_prefix("rename to ") {
                if let Some(f) = current_file.as_mut() {
                    f.new_path = strip_diff_prefix(to);
                }
                continue;
            }

            if let Some(path) = line.strip_prefix("--- ") {
                // Standalone unified diff without `diff --git`
                if current_file.is_none()
                    || (current_file.as_ref().is_some_and(|f| !f.hunks.is_empty()))
                {
                    flush_file(&mut files, &mut current_file, &mut current_hunk);
                    let old_p = strip_diff_prefix(path.split('\t').next().unwrap_or(path));
                    current_file = Some(FileDiff {
                        is_added: old_p == "/dev/null",
                        old_path: old_p,
                        new_path: String::new(),
                        renamed_from: None,
                        is_deleted: false,
                        is_binary: false,
                        hunks: Vec::new(),
                        truncated_lines: Vec::new(),
                    });
                } else if let Some(f) = current_file.as_mut() {
                    let old_p = strip_diff_prefix(path.split('\t').next().unwrap_or(path));
                    f.is_added = old_p == "/dev/null";
                    f.old_path = old_p;
                }
                continue;
            }

            if let Some(path) = line.strip_prefix("+++ ") {
                if let Some(f) = current_file.as_mut() {
                    let new_p = strip_diff_prefix(path.split('\t').next().unwrap_or(path));
                    f.is_deleted = new_p == "/dev/null";
                    f.new_path = new_p;
                }
                continue;
            }

            if line.starts_with("Binary files ") || line == "GIT binary patch" {
                if let Some(f) = current_file.as_mut() {
                    f.is_binary = true;
                }
                continue;
            }

            if line.starts_with("deleted file mode ") {
                if let Some(f) = current_file.as_mut() {
                    f.is_deleted = true;
                }
                continue;
            }

            if line.starts_with("new file mode ") {
                if let Some(f) = current_file.as_mut() {
                    f.is_added = true;
                }
                continue;
            }
        }

        if let Some((os, oc, ns, nc)) = parse_hunk_header(line) {
            flush_hunk(&mut current_file, &mut current_hunk);
            old_line = os;
            new_line = ns;
            old_rem = oc;
            new_rem = nc;
            current_hunk = Some(Hunk {
                old_start: os,
                new_start: ns,
                section: line.splitn(3, "@@").nth(2).unwrap_or("").trim().to_string(),
                lines: Vec::new(),
            });
            continue;
        }

        if let Some(hunk) = current_hunk.as_mut() {
            if line == r"\ No newline at end of file" {
                continue;
            }
            let skip_body = current_file
                .as_ref()
                .is_some_and(|f| f.is_binary || should_skip_path(f.path()));

            if let Some(content) = line.strip_prefix('+') {
                if !skip_body {
                    if content.len() <= MAX_LINE_BYTES {
                        hunk.lines.push(DiffLine {
                            kind: LineKind::Added,
                            old_line: None,
                            new_line: Some(new_line),
                            content: content.to_string(),
                        });
                    } else if let Some(f) = current_file.as_mut() {
                        f.truncated_lines.push(new_line);
                    }
                }
                new_line += 1;
                new_rem = new_rem.saturating_sub(1);
            } else if let Some(content) = line.strip_prefix('-') {
                if !skip_body {
                    if content.len() <= MAX_LINE_BYTES {
                        hunk.lines.push(DiffLine {
                            kind: LineKind::Removed,
                            old_line: Some(old_line),
                            new_line: None,
                            content: content.to_string(),
                        });
                    } else if let Some(f) = current_file.as_mut() {
                        f.truncated_lines.push(old_line);
                    }
                }
                old_line += 1;
                old_rem = old_rem.saturating_sub(1);
            } else if let Some(content) = line.strip_prefix(' ') {
                if !skip_body && content.len() <= MAX_LINE_BYTES {
                    hunk.lines.push(DiffLine {
                        kind: LineKind::Context,
                        old_line: Some(old_line),
                        new_line: Some(new_line),
                        content: content.to_string(),
                    });
                }
                old_line += 1;
                new_line += 1;
                old_rem = old_rem.saturating_sub(1);
                new_rem = new_rem.saturating_sub(1);
            }
        }
    }

    flush_file(&mut files, &mut current_file, &mut current_hunk);
    files
}

#[cfg(test)]
mod tests {
    use super::{parse_unified_diff, LineKind};

    #[test]
    fn crlf_hunk_preserves_content_and_line_numbers() {
        let files = parse_unified_diff(concat!(
            "--- a/tests/test_api.py\n+++ b/tests/test_api.py\n",
            "@@ -7,2 +7,2 @@\n",
            " def test_api():\r\n",
            "-    assert old\r\n",
            "+    assert new\r\n",
        ));
        let lines = &files[0].hunks[0].lines;
        let actual: Vec<_> = lines
            .iter()
            .map(|l| (l.kind, l.old_line, l.new_line, l.content.as_str()))
            .collect();
        assert_eq!(
            actual,
            [
                (LineKind::Context, Some(7), Some(7), "def test_api():"),
                (LineKind::Removed, Some(8), None, "    assert old"),
                (LineKind::Added, None, Some(8), "    assert new"),
            ]
        );
    }

    #[test]
    fn quoted_paths_decode_escaped_quotes_and_utf8() {
        let files = parse_unified_diff(
            r#"diff --git "a/tests/caf\303\251 \"one\".rs" "b/tests/caf\303\251 \"one\".rs"
--- "a/tests/caf\303\251 \"one\".rs"
+++ "b/tests/caf\303\251 \"one\".rs"
@@ -1 +1 @@
-old
+new
"#,
        );
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].old_path, "tests/café \"one\".rs");
        assert_eq!(files[0].new_path, "tests/café \"one\".rs");
        assert_eq!(files[0].hunks[0].lines.len(), 2);
    }

    #[test]
    fn mode_only_change_stays_separate_from_the_next_hunk() {
        let files = parse_unified_diff(concat!(
            "diff --git a/tests/my script.py b/tests/my script.py\n",
            "old mode 100755\nnew mode 100644\n",
            "diff --git a/tests/other.py b/tests/other.py\n",
            "--- a/tests/other.py\n+++ b/tests/other.py\n",
            "@@ -1 +1 @@\n-old\n+new\n",
        ));
        assert_eq!(files.len(), 2);
        let mode = &files[0];
        assert_eq!(mode.old_path, "tests/my script.py");
        assert_eq!(mode.new_path, "tests/my script.py");
        assert!(!mode.is_added && !mode.is_deleted && !mode.is_binary);
        assert!(mode.hunks.is_empty());
        assert_eq!(files[1].path(), "tests/other.py");
        assert_eq!(files[1].hunks.len(), 1);
    }
}
