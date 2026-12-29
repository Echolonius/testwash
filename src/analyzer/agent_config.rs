use crate::diff::{FileDiff, LineKind};
use crate::model::{Finding, Language, Severity};

pub fn is_agent_config_path(path: &str) -> bool {
    let norm = path.replace('\\', "/").to_ascii_lowercase();
    let base = norm.rsplit('/').next().unwrap_or(&norm);
    matches!(
        base,
        ".mcp.json"
            | "mcp.json"
            | "server.json"
            | "hooks.json"
            | "agents.md"
            | "claude.md"
            | "gemini.md"
    ) || norm.ends_with(".claude/settings.json")
        || norm.ends_with(".codex/hooks.json")
        || norm.ends_with(".codex/config.toml")
        || norm.ends_with(".gemini/settings.json")
        || norm.ends_with(".cursor/hooks.json")
        || norm.contains(".github/hooks/")
}

fn is_unpinned_mcp_line(line: &str) -> bool {
    let trimmed = line.trim();
    if !(trimmed.contains("\"npx\"")
        || trimmed.contains("\"uvx\"")
        || trimmed.contains("npx ")
        || trimmed.contains("uvx "))
    {
        return false;
    }
    // Check if the package token after npx/uvx contains an explicit version pin (`@` or `==`).
    if let Some(idx) = trimmed.find("npx").or_else(|| trimmed.find("uvx")) {
        let rest = trimmed[idx + 3..].trim_start();
        let pkg = rest
            .split(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',' || c == ']')
            .find(|s| !s.is_empty() && !s.starts_with('-'))
            .unwrap_or("");
        let lower = pkg.to_ascii_lowercase();
        let has_pkg = lower.contains("mcp")
            || lower.contains("server")
            || lower.contains("package")
            || lower.contains("testwash");
        let has_pin = pkg.contains("==") || pkg.rfind('@').is_some_and(|pos| pos > 0);
        return has_pkg && !has_pin;
    }
    false
}

fn is_wildcard_permission_line(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    let lower = compact.to_ascii_lowercase();
    lower.contains("\"allow\":[\"*\"]")
        || lower.contains("\"permissions\":[\"*\"]")
        || lower.contains("\"autoapprove\":[\"*\"]")
        || lower.contains("\"bash(*)\"")
        || lower.contains("bash(*)")
        || lower.contains("approval_policy=\"never\"")
        || lower.contains("approval_policy='never'")
        || lower.contains("sandbox_mode=\"danger-full-access\"")
        || lower.contains("sandbox_mode='danger-full-access'")
}

/// Analyze unified diffs of agent/MCP config files (opt-in `agent/*` rules, off by default).
pub fn analyze(file: &FileDiff) -> Vec<Finding> {
    if file.is_binary || !is_agent_config_path(file.path()) {
        return Vec::new();
    }
    let path = file.path();
    let mut findings = Vec::new();

    for hunk in &file.hunks {
        for dl in &hunk.lines {
            match dl.kind {
                LineKind::Added => {
                    let line_no = dl.new_line.unwrap_or(1);
                    if is_unpinned_mcp_line(&dl.content) {
                        findings.push(Finding {
                            rule_id: "agent/unpinned-mcp-package".to_string(),
                            severity: Severity::Warning,
                            language: Language::Yaml,
                            file: path.to_string(),
                            line: line_no,
                            message: "Added unpinned npx/uvx MCP package reference".to_string(),
                            evidence: dl.content.trim().to_string(),
                        });
                    }
                    if is_wildcard_permission_line(&dl.content) {
                        findings.push(Finding {
                            rule_id: "agent/wildcard-tool-permission".to_string(),
                            severity: Severity::Warning,
                            language: Language::Yaml,
                            file: path.to_string(),
                            line: line_no,
                            message: "Added wildcard tool permission in agent configuration"
                                .to_string(),
                            evidence: dl.content.trim().to_string(),
                        });
                    }
                }
                LineKind::Removed => {
                    let lower = dl.content.to_ascii_lowercase();
                    if lower.contains("testwash")
                        && (lower.contains("--hook-target") || lower.contains("--format hook"))
                    {
                        findings.push(Finding {
                            rule_id: "agent/hook-disabled".to_string(),
                            severity: Severity::Warning,
                            language: Language::Yaml,
                            file: path.to_string(),
                            line: dl.old_line.unwrap_or(1),
                            message: "Removed testwash hook command from agent configuration"
                                .to_string(),
                            evidence: dl.content.trim().to_string(),
                        });
                    }
                }
                LineKind::Context => {}
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::parse_unified_diff;

    fn run_agent(diff: &str) -> Vec<Finding> {
        parse_unified_diff(diff).iter().flat_map(analyze).collect()
    }

    #[test]
    fn catches_unpinned_mcp_wildcard_and_removed_hook() {
        let diff = "\
diff --git a/.mcp.json b/.mcp.json
index 1111111..2222222 100644
--- a/.mcp.json
+++ b/.mcp.json
@@ -1,2 +1,4 @@
 {
+  \"command\": \"npx @modelcontextprotocol/server-filesystem\"
+  \"command\": \"uvx mcp-server-sqlite\"
 }
diff --git a/.claude/settings.json b/.claude/settings.json
index 1111111..2222222 100644
--- a/.claude/settings.json
+++ b/.claude/settings.json
@@ -1,3 +1,3 @@
 {
+  \"allow\": [\"*\"]
-  \"command\": \"testwash --staged --format hook --hook-target claude-code\"
 }
";
        let f = run_agent(diff);
        assert!(
            f.iter().any(|x| x.rule_id == "agent/unpinned-mcp-package"),
            "got: {f:?}"
        );
        assert!(
            f.iter()
                .any(|x| x.rule_id == "agent/wildcard-tool-permission"),
            "got: {f:?}"
        );
        assert!(
            f.iter().any(|x| x.rule_id == "agent/hook-disabled"),
            "got: {f:?}"
        );
    }

    #[test]
    fn pinned_mcp_and_non_agent_files_stay_clean() {
        let diff = "\
diff --git a/.mcp.json b/.mcp.json
index 1111111..2222222 100644
--- a/.mcp.json
+++ b/.mcp.json
@@ -1,2 +1,3 @@
+  \"command\": \"uvx mcp-server-sqlite==1.2.3\"
diff --git a/package.json b/package.json
index 1111111..2222222 100644
--- a/package.json
+++ b/package.json
@@ -1,2 +1,3 @@
+  \"allow\": [\"*\"]
";
        assert!(run_agent(diff).is_empty());
    }

    #[test]
    fn codex_config_toml_flags_bypass_settings_and_keeps_safe_defaults_clean() {
        let diff = "\
diff --git a/.codex/config.toml b/.codex/config.toml
index 1111111..2222222 100644
--- a/.codex/config.toml
+++ b/.codex/config.toml
@@ -1,2 +1,7 @@
+approval_policy = \"never\"
+sandbox_mode = \"danger-full-access\"
+args = [\"npx\", \"-y\", \"some-mcp-server\"]
+approval_policy = \"on-request\"
+sandbox_mode = \"workspace-write\"
";
        let f = run_agent(diff);
        let wildcards: Vec<_> = f
            .iter()
            .filter(|x| x.rule_id == "agent/wildcard-tool-permission")
            .collect();
        assert_eq!(wildcards.len(), 2, "expected 2 bypass flags: {f:?}");
        assert!(
            f.iter().any(|x| x.rule_id == "agent/unpinned-mcp-package"),
            "expected unpinned mcp flag: {f:?}"
        );
    }

    #[test]
    fn gemini_settings_and_gemini_md_flag_wildcards_unpinned_mcp_and_removed_hook() {
        let diff = "\
diff --git a/.gemini/settings.json b/.gemini/settings.json
index 1111111..2222222 100644
--- a/.gemini/settings.json
+++ b/.gemini/settings.json
@@ -1,4 +1,5 @@
 {
+  \"autoApprove\": [\"*\"],
+  \"command\": \"npx mcp-server-fetch\",
-  \"command\": \"testwash --staged --format hook --hook-target gemini\"
 }
diff --git a/GEMINI.md b/GEMINI.md
index 1111111..2222222 100644
--- a/GEMINI.md
+++ b/GEMINI.md
@@ -1,2 +1,4 @@
 # Project Rules
+Run `uvx my-mcp-tool` when checking state.
+Allow `Bash(*)` for quick edits.
";
        let f = run_agent(diff);
        assert!(is_agent_config_path(".gemini/settings.json"));
        assert!(is_agent_config_path("sub/dir/.gemini/settings.json"));
        assert!(is_agent_config_path("GEMINI.md"));
        assert!(is_agent_config_path("docs/gemini.md"));
        assert_eq!(
            f.iter()
                .filter(|x| x.rule_id == "agent/wildcard-tool-permission")
                .count(),
            2,
            "expected 2 wildcard flags: {f:?}"
        );
        assert_eq!(
            f.iter()
                .filter(|x| x.rule_id == "agent/unpinned-mcp-package")
                .count(),
            2,
            "expected 2 unpinned MCP flags: {f:?}"
        );
        assert_eq!(
            f.iter()
                .filter(|x| x.rule_id == "agent/hook-disabled")
                .count(),
            1,
            "expected 1 hook-disabled flag: {f:?}"
        );
    }

    #[test]
    fn gemini_pinned_mcp_and_safe_settings_stay_clean() {
        let diff = "\
diff --git a/.gemini/settings.json b/.gemini/settings.json
index 1111111..2222222 100644
--- a/.gemini/settings.json
+++ b/.gemini/settings.json
@@ -1,2 +1,4 @@
 {
+  \"command\": \"npx @modelcontextprotocol/server-filesystem@1.2.3\",
+  \"command\": \"testwash --staged --format hook --hook-target gemini\"
 }
";
        assert!(run_agent(diff).is_empty());
    }

    #[test]
    fn edge_cases_ignore_binary_non_hook_removals_and_nested_github_hooks() {
        assert!(is_agent_config_path(".github/hooks/pre-commit.json"));
        assert!(is_agent_config_path("sub/.cursor/hooks.json"));
        assert!(is_agent_config_path("AGENTS.MD"));
        assert!(!is_agent_config_path("docs/readme.md"));

        let diff = "\
diff --git a/.mcp.json b/.mcp.json
index 1111111..2222222 100644
--- a/.mcp.json
+++ b/.mcp.json
@@ -1,3 +1,3 @@
 {
-  \"command\": \"echo unrelated\"
+  \"command\": \"npx -y some-mcp-pkg@2.0.1\"
 }
diff --git a/.github/hooks/test.json b/.github/hooks/test.json
index 1111111..2222222 100644
--- a/.github/hooks/test.json
+++ b/.github/hooks/test.json
@@ -1,2 +1,3 @@
 {
+  \"permissions\": [\"*\"]
 }
";
        let f = run_agent(diff);
        assert_eq!(f.len(), 1, "expected only wildcard flag: {f:?}");
        assert_eq!(f[0].rule_id, "agent/wildcard-tool-permission");
    }
}
