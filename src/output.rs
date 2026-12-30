use anyhow::Result;
use serde_json::{json, Value};

use crate::model::{Report, Severity};
use crate::rules::RULES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
    Sarif,
    Html,
    Markdown,
    Hook,
    Junit,
    GitLabCodeQuality,
    GitHubAnnotations,
    Ndjson,
}

/// Redact raw source snippets from every finding in place for secret-sensitive CI logs
/// and reports. Replaces `evidence` with `"[redacted]"` and `message` with the rule's
/// static `short_description` (or a generic placeholder for custom rules), while keeping
/// `rule_id`, `severity`, `language`, `file`, `line`, and summary counts intact.
pub fn redact_evidence(report: &mut Report) {
    for f in &mut report.findings {
        f.evidence = "[redacted]".to_string();
        f.message = RULES
            .iter()
            .find(|r| r.id == f.rule_id)
            .map(|r| r.short_description.to_string())
            .unwrap_or_else(|| format!("Rule `{}` matched (details redacted)", f.rule_id));
    }
}

pub fn render(report: &Report, format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Text => Ok(render_text(report)),
        OutputFormat::Json => Ok(serde_json::to_string_pretty(report)?),
        OutputFormat::Sarif => Ok(serde_json::to_string_pretty(&render_sarif(report))?),
        OutputFormat::Html => Ok(render_html(report)),
        OutputFormat::Markdown => Ok(render_markdown(report)),
        OutputFormat::Hook => render_hook(report, report.summary.total > 0),
        OutputFormat::Junit => Ok(render_junit(report)),
        OutputFormat::GitLabCodeQuality => render_gitlab_codequality(report),
        OutputFormat::GitHubAnnotations => Ok(render_github_annotations(report)),
        OutputFormat::Ndjson => render_ndjson(report),
    }
}

/// Render a zero-dependency JUnit XML report for Jenkins, GitLab, and CircleCI test UIs.
fn render_junit(report: &Report) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    if report.findings.is_empty() {
        out.push_str(&format!(
            "<testsuites tests=\"1\" failures=\"0\" errors=\"0\">\n  <testsuite name=\"testwash\" tests=\"1\" failures=\"0\" errors=\"0\">\n    <testcase classname=\"testwash\" name=\"clean ({} file(s))\"/>\n  </testsuite>\n</testsuites>\n",
            report.summary.files_scanned
        ));
        return out;
    }
    let total = report.findings.len();
    out.push_str(&format!(
        "<testsuites tests=\"{total}\" failures=\"{total}\" errors=\"0\">\n  <testsuite name=\"testwash\" tests=\"{total}\" failures=\"{total}\" errors=\"0\">\n"
    ));
    for f in &report.findings {
        let cls = escape_xml(&f.rule_id);
        let name = escape_xml(&format!("{}:{}", f.file, f.line));
        let msg = escape_xml(&f.message);
        let body = escape_xml(&format!(
            "[{}] {} {}:{}: {}\n{}",
            f.severity.as_str().to_ascii_uppercase(),
            f.rule_id,
            f.file,
            f.line,
            f.message,
            f.evidence
        ));
        out.push_str(&format!(
            "    <testcase classname=\"{cls}\" name=\"{name}\">\n      <failure type=\"{cls}\" message=\"{msg}\">{body}</failure>\n    </testcase>\n"
        ));
    }
    out.push_str("  </testsuite>\n</testsuites>\n");
    out
}

/// Compact one-line summary for `--summary-only` stderr output on large monorepo PRs.
pub fn format_summary_only(report: &Report) -> String {
    let outcome = format_outcome_summary(&report.findings);
    let note = format_counts_note(report.summary.suppressed, report.summary.baselined, false);
    if report.findings.is_empty() {
        format!(
            "testwash: clean (0 findings across {} file(s)){note}",
            report.summary.files_scanned
        )
    } else if outcome.is_empty() {
        format!(
            "testwash: {} finding(s) ({} error(s), {} warning(s)) across {} file(s){note}",
            report.summary.total,
            report.summary.errors,
            report.summary.warnings,
            report.summary.files_scanned
        )
    } else {
        format!(
            "testwash: {} finding(s) ({} error(s), {} warning(s)) across {} file(s) — {outcome}{note}",
            report.summary.total,
            report.summary.errors,
            report.summary.warnings,
            report.summary.files_scanned
        )
    }
}

/// Render a compact, single-line JSON decision payload designed for AI coding agent hooks.
/// `blocked` should match the process exit decision (`false` -> exit 0, `true` -> exit 1).
pub fn render_hook(report: &Report, blocked: bool) -> Result<String> {
    let decision = if blocked { "block" } else { "allow" };
    let note = format_counts_note(report.summary.suppressed, report.summary.baselined, false);
    let summary = if report.findings.is_empty() {
        format!(
            "testwash: clean (0 findings across {} file(s)){note}",
            report.summary.files_scanned
        )
    } else if blocked {
        format!(
            "testwash: blocked — {} finding(s) ({} error(s), {} warning(s)){note}. Fix weakened, skipped, or deleted tests before continuing.",
            report.summary.total, report.summary.errors, report.summary.warnings
        )
    } else {
        format!(
            "testwash: allowed — {} finding(s) ({} error(s), {} warning(s)) within configured threshold{note}",
            report.summary.total, report.summary.errors, report.summary.warnings
        )
    };
    let findings: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "rule_id": f.rule_id,
                "severity": f.severity.as_str(),
                "file": f.file,
                "line": f.line,
                "message": f.message,
                "remediation": remediation_hint(&f.rule_id),
            })
        })
        .collect();
    let payload = json!({
        "decision": decision,
        "summary": summary,
        "errors": report.summary.errors,
        "warnings": report.summary.warnings,
        "suppressed": report.summary.suppressed,
        "baselined": report.summary.baselined,
        "findings": findings,
    });
    let mut out = serde_json::to_string(&payload)?;
    out.push('\n');
    Ok(out)
}

/// Target agent hook schema and exit-code contract for `--format hook`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HookTarget {
    #[default]
    Generic,
    ClaudeCode,
    Codex,
    Gemini,
    Cursor,
    Copilot,
    Aider,
}

/// Rendered stdout, stderr, and exit code for an agent hook target.
pub struct HookRendered {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: u8,
}

/// Render a hook response tailored to the target AI coding agent's blocking contract.
pub fn render_hook_for(report: &Report, blocked: bool, target: HookTarget) -> Result<HookRendered> {
    match target {
        HookTarget::Generic => Ok(HookRendered {
            stdout: render_hook(report, blocked)?,
            stderr: String::new(),
            exit_code: if blocked { 1 } else { 0 },
        }),
        HookTarget::ClaudeCode | HookTarget::Codex | HookTarget::Gemini => {
            if blocked {
                Ok(HookRendered {
                    stdout: String::new(),
                    stderr: render_text(report),
                    exit_code: 2,
                })
            } else {
                Ok(HookRendered {
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: 0,
                })
            }
        }
        HookTarget::Cursor => {
            let payload = if blocked {
                let msg = render_text(report);
                json!({
                    "permission": "deny",
                    "user_message": msg,
                    "agent_message": msg,
                })
            } else {
                json!({ "permission": "allow" })
            };
            let mut out = serde_json::to_string(&payload)?;
            out.push('\n');
            Ok(HookRendered {
                stdout: out,
                stderr: String::new(),
                exit_code: if blocked { 2 } else { 0 },
            })
        }
        HookTarget::Copilot => {
            let payload = if blocked {
                json!({
                    "permissionDecision": "deny",
                    "permissionDecisionReason": render_text(report),
                })
            } else {
                json!({ "permissionDecision": "allow" })
            };
            let mut out = serde_json::to_string(&payload)?;
            out.push('\n');
            Ok(HookRendered {
                stdout: out,
                stderr: String::new(),
                exit_code: 0,
            })
        }
        HookTarget::Aider => Ok(HookRendered {
            stdout: if blocked {
                render_text(report)
            } else {
                String::new()
            },
            stderr: String::new(),
            exit_code: if blocked { 1 } else { 0 },
        }),
    }
}

fn escape_md_cell(s: &str) -> String {
    s.replace('|', "\\|")
        .replace(['\r', '\n'], " ")
        .replace('`', "\\`")
}

fn format_counts_note(suppressed: usize, baselined: usize, markdown: bool) -> String {
    let mut parts = Vec::new();
    if suppressed > 0 {
        if markdown {
            parts.push(format!("{suppressed} suppressed by `testwash:allow`"));
        } else {
            parts.push(format!("{suppressed} suppressed by testwash:allow"));
        }
    }
    if baselined > 0 {
        parts.push(format!("{baselined} baselined"));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

const OUTCOME_ORDER: &[&str] = &[
    "deleted",
    "skipped",
    "weakened",
    "suppression",
    "snapshot/harness",
    "ci/policy",
    "other",
];

pub fn remediation_hint(rule_id: &str) -> &'static str {
    match rule_id {
        "ci/workflow-weakened" => "Keep CI failure gates and build-file test steps enforcing failures; remove `continue-on-error`, `|| true`, skip flags, or disabled test stages.",
        "diff/policy-weakened" => "Do not weaken `testwash.toml` (lower profile, raise thresholds, disable rules/languages, or add broad ignores) in the same PR; keep policy edits separate and reviewed.",
        "diff/policy-modified" => "Ensure edits to `testwash.toml` are intentional, clearly documented, and reviewed separately from code changes.",
        "diff/line-truncated" => "A diff line exceeded the 8 KiB parser cap and was not fully inspected; split or inspect the oversized line directly before merging.",
        "diff/hidden-unicode" => "Remove invisible zero-width or bidirectional Unicode control characters (Trojan Source risk) from test, CI, and policy files.",
        "deep/tautology-assert" => "Replace the trivial always-true assertion with a check against a real computed output or boundary condition.",
        "deep/empty-test-body" => "Add meaningful assertions exercising the behavior under test, or remove the stub test intentionally if unneeded.",
        "deep/dead-guard-or-swallow" => "Remove dead constant guards, early returns, or empty/log-only catch/recover blocks so failures propagate and fail the test.",
        "deep/mocked-subject" => "Mock external dependencies rather than the unit under test so the test exercises real production logic.",
        "deep/inequality-loosening" => "Restore the exact equality check or verify the expected value changed intentionally.",
        "deep/early-exit-bypass" => "Remove the zero-exit call from the test so assertions execute and failures propagate normally.",
        "deep/prod-test-env-branch" => "Remove test-only environment or compile-time branches from production code; inject dependencies or test doubles instead.",
        "deep/operator-overload-in-test" => "Remove equality or truthiness overrides added in test files so assertions compare real values.",
        "deep/hardcoded-return-in-prod" => "Replace the hardcoded input/output shortcut with general production logic.",
        "agent/unpinned-mcp-package" => "Pin the MCP package reference to an exact immutable version instead of an unpinned npx/uvx target.",
        "agent/wildcard-tool-permission" => "Replace wildcard tool permissions with an explicit least-privilege allowlist.",
        "agent/hook-disabled" => "Keep the testwash hook command configured so agent edits stay gated.",
        "diff/test-file-renamed" => "Keep the test file under a recognized test path pattern so test discovery continues to run it.",
        "diff/snapshot-modified" => "Confirm snapshot changes match intended behavior changes and review the diff carefully.",
        "diff/harness-modified" => "Ensure shared test setup/harness changes do not globally skip tests, mock subjects, or soften assertions.",
        "python/tolerance-loosened" => "Restore the original numeric tolerance (rel=/abs=) or justify and review the loosened bound separately.",
        "python/broad-except" => "Catch only the specific expected exception type (or use pytest.raises) instead of swallowing broad exceptions.",
        _ => match outcome_bucket(rule_id) {
            "deleted" => "Restore the deleted test or parameter case, or move it to an active test file in the same diff.",
            "skipped" => "Remove the skip/disable marker and fix the underlying failure; if genuinely environment-gated, use a documented dynamic guard or explicit policy.",
            "weakened" => "Preserve the original assertion strength and error handling; fix the production code instead of loosening the test.",
            "suppression" => "Address the specific error or warning directly instead of adding broad suppressions or catch-all blocks.",
            "snapshot/harness" => "Avoid changing shared test harnesses or snapshots unless the behavior change is intentional and reviewed.",
            "ci/policy" => "Keep CI failure gates and testwash.toml strictness intact; do not bypass checks with `|| true`, skip flags, or weakened thresholds.",
            _ => "Review this finding and ensure test coverage and verification strength are preserved.",
        },
    }
}

fn outcome_bucket(rule_id: &str) -> &'static str {
    let (prefix, suffix) = rule_id.split_once('/').unwrap_or(("", rule_id));
    match (prefix, suffix) {
        (_, "deleted-test" | "test-file-deleted" | "test-file-renamed") => "deleted",
        (
            _,
            "added-skip"
            | "added-conditional-skip"
            | "added-ignore"
            | "added-ignore-with-reason"
            | "added-todo",
        ) => "skipped",
        (_, "assertion-weakened" | "tolerance-loosened") | ("deep", _) => "weakened",
        (_, "added-allow" | "added-suppression" | "broad-except") => "suppression",
        (_, "snapshot-modified" | "harness-modified") => "snapshot/harness",
        ("ci" | "agent", _)
        | (_, "policy-modified" | "policy-weakened" | "line-truncated" | "hidden-unicode") => {
            "ci/policy"
        }
        _ => "other",
    }
}

fn format_outcome_summary(findings: &[crate::model::Finding]) -> String {
    let mut counts = [0usize; 7];
    for f in findings {
        let bucket = outcome_bucket(&f.rule_id);
        if let Some(idx) = OUTCOME_ORDER.iter().position(|&b| b == bucket) {
            counts[idx] += 1;
        }
    }
    let parts: Vec<String> = OUTCOME_ORDER
        .iter()
        .zip(counts.iter())
        .filter(|(_, &c)| c > 0)
        .map(|(&label, &c)| format!("{c} {label}"))
        .collect();
    parts.join(" · ")
}

/// Render a compact, GitHub-PR-comment-ready Markdown summary table with a
/// scannable outcome inventory above the per-finding detail rows.
fn render_markdown(report: &Report) -> String {
    let note = format_counts_note(report.summary.suppressed, report.summary.baselined, true);
    if report.findings.is_empty() {
        return format!(
            "### testwash: clean\n\n0 findings across {} file(s){note}.\n",
            report.summary.files_scanned
        );
    }

    let mut out = format!(
        "### testwash: {} finding(s) ({} error(s), {} warning(s)){note}\n\n",
        report.summary.total, report.summary.errors, report.summary.warnings
    );
    let outcome_line = format_outcome_summary(&report.findings);
    if !outcome_line.is_empty() {
        out.push_str(&format!("**Test changes by outcome:** {outcome_line}\n\n"));
    }
    out.push_str("| Level | Rule | Location | Message |\n");
    out.push_str("| --- | --- | --- | --- |\n");
    for f in &report.findings {
        let level = f.severity.as_str().to_ascii_uppercase();
        out.push_str(&format!(
            "| {level} | `{}` | `{}:{}` | {} |\n",
            escape_md_cell(&f.rule_id),
            escape_md_cell(&f.file),
            f.line,
            escape_md_cell(&f.message),
        ));
    }
    out
}

fn render_text(report: &Report) -> String {
    let note = format_counts_note(report.summary.suppressed, report.summary.baselined, false);
    if report.findings.is_empty() {
        return format!(
            "testwash: clean (0 findings across {} file(s)){note}\n",
            report.summary.files_scanned
        );
    }

    let mut out = String::new();
    for f in &report.findings {
        let level = match f.severity {
            Severity::Error => "ERROR",
            Severity::Warning => "WARN ",
        };
        out.push_str(&format!(
            "{level} [{}] {}:{}: {}\n  {}\n",
            f.rule_id, f.file, f.line, f.message, f.evidence
        ));
    }
    out.push_str(&format!(
        "\ntestwash: {} finding(s) ({} error(s), {} warning(s)) across {} file(s){note}\n",
        report.summary.total,
        report.summary.errors,
        report.summary.warnings,
        report.summary.files_scanned
    ));
    out
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Escape text for XML 1.0 attributes/elements and strip disallowed C0 control characters
/// (`0x00..=0x08`, `0x0B`, `0x0C`, `0x0E..=0x1F`) while preserving `\t`, `\n`, `\r`, and UTF-8.
fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\x00'..='\x08' | '\x0B' | '\x0C' | '\x0E'..='\x1F' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// Render a standalone, offline, zero-JS HTML report with a strict Content-Security-Policy.
fn render_html(report: &Report) -> String {
    let status_label = if report.findings.is_empty() {
        "CLEAN"
    } else if report.summary.errors > 0 {
        "ERRORS FOUND"
    } else {
        "WARNINGS FOUND"
    };
    let status_class = if report.findings.is_empty() {
        "clean"
    } else if report.summary.errors > 0 {
        "error"
    } else {
        "warning"
    };

    let mut rows = String::new();
    if report.findings.is_empty() {
        rows.push_str(
            r#"<tr><td colspan="4" class="empty">No test-weakening findings detected.</td></tr>"#,
        );
    } else {
        for f in &report.findings {
            let sev_class = match f.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            let sev_label = f.severity.as_str().to_ascii_uppercase();
            rows.push_str(&format!(
                r#"<tr>
  <td><span class="badge {sev_class}">{sev_label}</span></td>
  <td class="mono">{rule}</td>
  <td class="mono">{file}:{line}</td>
  <td>
    <div class="msg">{msg}</div>
    <pre class="ev">{ev}</pre>
  </td>
</tr>
"#,
                rule = escape_html(&f.rule_id),
                file = escape_html(&f.file),
                line = f.line,
                msg = escape_html(&f.message),
                ev = escape_html(&f.evidence),
            ));
        }
    }

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline';">
<meta name="testwash-i18n" content="primary=en; secondary=ja; scope=top20; policy=translate-prose-preserve-identifiers">
<title>testwash report — {status_label}</title>
<style>
  :root {{
    --bg: #f8fafc;
    --surface: #ffffff;
    --surface-subtle: #f1f5f9;
    --border: #e2e8f0;
    --border-strong: #cbd5e1;
    --text: #0f172a;
    --text-secondary: #475569;
    --text-muted: #64748b;
    --accent: #4f46e5;
    --err-bg: #fef2f2;
    --err-fg: #b91c1c;
    --err-border: #fecaca;
    --warn-bg: #fffbeb;
    --warn-fg: #b45309;
    --warn-border: #fde68a;
    --ok-bg: #ecfdf5;
    --ok-fg: #047857;
    --ok-border: #a7f3d0;
    --shadow: 0 1px 3px rgba(15, 23, 42, 0.05), 0 1px 2px rgba(15, 23, 42, 0.03);
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    min-height: 100vh;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
    font-size: 14px;
    line-height: 1.6;
    color: var(--text);
    background: var(--bg);
    -webkit-font-smoothing: antialiased;
  }}
  main {{
    max-width: 1080px;
    margin: 36px auto;
    padding: 0 24px 48px;
  }}
  header {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
    padding: 24px 28px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    box-shadow: var(--shadow);
    margin-bottom: 20px;
  }}
  h1 {{
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--text);
  }}
  .sub {{
    color: var(--text-muted);
    font-size: 13px;
    margin-top: 4px;
  }}
  .cards {{
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
    margin-bottom: 24px;
  }}
  @media (max-width: 720px) {{
    .cards {{ grid-template-columns: repeat(2, minmax(0, 1fr)); }}
  }}
  .card {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: var(--shadow);
    padding: 18px 20px;
  }}
  .card .k {{
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }}
  .card .v {{
    font-size: 28px;
    font-weight: 700;
    color: var(--text);
    margin-top: 6px;
    letter-spacing: -0.02em;
  }}
  .badge {{
    display: inline-flex;
    align-items: center;
    padding: 5px 12px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    border: 1px solid transparent;
    white-space: nowrap;
  }}
  .badge.error {{ background: var(--err-bg); color: var(--err-fg); border-color: var(--err-border); }}
  .badge.warning {{ background: var(--warn-bg); color: var(--warn-fg); border-color: var(--warn-border); }}
  .badge.clean {{ background: var(--ok-bg); color: var(--ok-fg); border-color: var(--ok-border); }}
  .table-wrap {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    box-shadow: var(--shadow);
    overflow: hidden;
  }}
  table {{
    width: 100%;
    border-collapse: collapse;
  }}
  thead tr {{
    background: var(--surface-subtle);
  }}
  th, td {{
    text-align: left;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
    vertical-align: top;
  }}
  th {{
    font-size: 11px;
    font-weight: 700;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }}
  tbody tr:hover {{ background: #f8fafc; }}
  tbody tr:last-child td {{ border-bottom: none; }}
  .mono {{
    font-family: ui-monospace, SFMono-Regular, "Cascadia Mono", Consolas, Menlo, monospace;
    font-size: 12.5px;
    color: var(--text-secondary);
    white-space: nowrap;
  }}
  .msg {{
    font-weight: 600;
    color: var(--text);
    margin-bottom: 8px;
    line-height: 1.45;
  }}
  .ev {{
    margin: 0;
    padding: 10px 12px;
    background: var(--surface-subtle);
    border: 1px solid var(--border);
    border-radius: 8px;
    color: var(--text-secondary);
    font-family: ui-monospace, SFMono-Regular, "Cascadia Mono", Consolas, Menlo, monospace;
    font-size: 12px;
    line-height: 1.5;
    overflow-x: auto;
    white-space: pre-wrap;
  }}
  .empty {{ text-align: center; color: var(--text-muted); padding: 36px 20px; }}
  footer {{
    margin-top: 24px;
    color: var(--text-muted);
    font-size: 12px;
    text-align: center;
  }}
  footer a {{ color: var(--accent); text-decoration: none; font-weight: 500; }}
  footer a:hover {{ text-decoration: underline; }}
  @media print {{
    body {{ background: #ffffff; min-height: auto; }}
    main {{ max-width: none; margin: 0; padding: 0; }}
    header, .card, .table-wrap {{ box-shadow: none; break-inside: avoid; }}
    .cards {{ gap: 10px; margin-bottom: 14px; }}
    tr {{ break-inside: avoid; }}
    .ev {{ white-space: pre-wrap; word-break: break-word; overflow-x: visible; }}
    footer {{ margin-top: 14px; }}
  }}
</style>
</head>
<body>
<main>
  <header>
    <div>
      <h1>testwash report</h1>
      <div class="sub">Offline static test-integrity gate &middot; Zero LLM &middot; v{version}{counts_sub}</div>
    </div>
    <span class="badge {status_class}">{status_label}</span>
  </header>
  <section class="cards">
    <div class="card"><div class="k">Files Scanned</div><div class="v">{files}</div></div>
    <div class="card"><div class="k">Total Findings</div><div class="v">{total}</div></div>
    <div class="card"><div class="k">Errors</div><div class="v">{errors}</div></div>
    <div class="card"><div class="k">Warnings</div><div class="v">{warnings}</div></div>
  </section>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>Level</th><th>Rule</th><th>Location</th><th>Details</th></tr>
      </thead>
      <tbody>
        {rows}
      </tbody>
    </table>
  </div>
  <footer>Generated locally by <a href="https://github.com/Echolonius/testwash">testwash</a> &middot; No scripts &middot; No network &middot; CSP: default-src 'none'</footer>
</main>
</body>
</html>
"#,
        version = escape_html(&report.version),
        counts_sub = escape_html(
            &format_counts_note(report.summary.suppressed, report.summary.baselined, false)
                .to_ascii_uppercase()
        ),
        files = report.summary.files_scanned,
        total = report.summary.total,
        errors = report.summary.errors,
        warnings = report.summary.warnings,
    )
}

/// Render newline-delimited JSON (one compact JSON object per finding) for streaming pipelines.
fn render_ndjson(report: &Report) -> Result<String> {
    let mut out = String::new();
    for f in &report.findings {
        out.push_str(&serde_json::to_string(f)?);
        out.push('\n');
    }
    Ok(out)
}

/// Escape a GitHub Actions workflow command property value (`file`, `title`).
fn escape_gh_property(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
        .replace(':', "%3A")
        .replace(',', "%2C")
}

/// Escape a GitHub Actions workflow command message payload.
fn escape_gh_data(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Render inline GitHub Actions workflow command annotations (`::error ...::...`).
fn render_github_annotations(report: &Report) -> String {
    let mut out = String::new();
    for f in &report.findings {
        let level = match f.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let file = escape_gh_property(&f.file);
        let title = escape_gh_property(&f.rule_id);
        let line = f.line.max(1);
        let msg = escape_gh_data(&f.message);
        out.push_str(&format!(
            "::{level} file={file},line={line},title={title}::{msg}\n"
        ));
    }
    out
}

/// GitLab folds results with the same fingerprint into one issue. Use the
/// existing line-independent baseline key and number identical occurrences
/// so shifting lines keeps the same issues and repeated matches stay visible.
fn render_gitlab_codequality(report: &Report) -> Result<String> {
    use crate::baseline::BaselineEntry;
    use crate::receipt::sha256_hex;
    use std::collections::BTreeMap;

    let mut occurrences = BTreeMap::new();
    let mut issues = Vec::with_capacity(report.findings.len());
    for f in &report.findings {
        let key = BaselineEntry::from_finding(f);
        let count = occurrences.entry(key.clone()).or_insert(0usize);
        *count += 1;
        let fingerprint = sha256_hex(&serde_json::to_vec(&(&key, *count))?);
        let severity = match f.severity {
            Severity::Error => "major",
            Severity::Warning => "minor",
        };
        issues.push(json!({
            "description": f.message,
            "check_name": f.rule_id,
            "fingerprint": fingerprint,
            "severity": severity,
            "location": {
                "path": key.file,
                "lines": { "begin": f.line.max(1) }
            }
        }));
    }
    Ok(serde_json::to_string_pretty(&issues)?)
}

fn render_sarif(report: &Report) -> Value {
    let rules: Vec<Value> = RULES
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "name": r.name,
                "shortDescription": { "text": r.short_description },
                "defaultConfiguration": { "level": r.default_severity.sarif_level() }
            })
        })
        .collect();

    let results: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            let line = f.line.max(1);
            let uri = f.file.replace('\\', "/");
            let uri = uri.strip_prefix("./").unwrap_or(&uri);
            let mut result = json!({
                "ruleId": f.rule_id,
                "level": f.severity.sarif_level(),
                "message": { "text": f.message },
                "locations": [
                    {
                        "physicalLocation": {
                            "artifactLocation": {
                                "uri": uri,
                                "uriBaseId": "%SRCROOT%"
                            },
                            "region": { "startLine": line }
                        }
                    }
                ]
            });
            if let Some(idx) = RULES.iter().position(|r| r.id == f.rule_id) {
                result["ruleIndex"] = json!(idx);
            }
            result
        })
        .collect();

    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [
            {
                "tool": {
                    "driver": {
                        "name": "testwash",
                        "version": report.version,
                        "informationUri": "https://github.com/Echolonius/testwash",
                        "rules": rules
                    }
                },
                "results": results
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::{format_outcome_summary, outcome_bucket, render, OutputFormat};
    use crate::analyze_diff;
    use crate::demo::DEMO_DIFF;
    use crate::model::{Finding, Language, Severity};

    #[test]
    fn ndjson_emits_one_valid_json_object_per_finding() {
        use crate::model::{Report, Summary};

        let empty = Report {
            version: "test".into(),
            summary: Summary::from_findings(&[], 2),
            findings: vec![],
        };
        assert_eq!(render(&empty, OutputFormat::Ndjson).unwrap(), "");

        let findings = vec![
            Finding {
                rule_id: "rust/added-ignore".into(),
                severity: Severity::Error,
                language: Language::Rust,
                file: "tests/a.rs".into(),
                line: 3,
                message: "Line 1\nLine 2".into(),
                evidence: "#[ignore]".into(),
            },
            Finding {
                rule_id: "python/added-skip".into(),
                severity: Severity::Warning,
                language: Language::Python,
                file: "tests/test_b.py".into(),
                line: 7,
                message: "Added skip".into(),
                evidence: "@pytest.mark.skip".into(),
            },
        ];
        let report = Report {
            version: "test".into(),
            summary: Summary::from_findings(&findings, 2),
            findings: findings.clone(),
        };
        let out = render(&report, OutputFormat::Ndjson).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(out.ends_with('\n'));
        for (line, expected) in lines.iter().zip(&findings) {
            let parsed: Finding = serde_json::from_str(line).unwrap();
            assert_eq!(parsed.rule_id, expected.rule_id);
            assert_eq!(parsed.file, expected.file);
            assert_eq!(parsed.line, expected.line);
            assert_eq!(parsed.message, expected.message);
        }
    }

    #[test]
    fn html_report_handles_550_findings_long_lines_and_escaping() {
        use crate::model::{Report, Summary};

        let long_snippet = "x".repeat(2048);
        let findings: Vec<Finding> = (0..550)
            .map(|i| Finding {
                rule_id: "rust/added-ignore".into(),
                severity: if i % 2 == 0 {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                language: Language::Rust,
                file: format!("tests/module_{i}/café_<script>.rs"),
                line: i + 1,
                message: format!("Finding #{i} <img src=x onerror=alert(1)> & \"quote\""),
                evidence: format!("#[ignore] // {long_snippet}"),
            })
            .collect();
        let report = Report {
            version: "0.25.0".into(),
            summary: Summary::from_findings(&findings, 550),
            findings,
        };
        let html = render(&report, OutputFormat::Html).unwrap();
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("@media print"));
        assert!(html.contains("ERRORS FOUND"));
        assert!(html.contains("<div class=\"k\">Total Findings</div><div class=\"v\">550</div>"));
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img src=x"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt; &amp; &quot;quote&quot;"));
        assert_eq!(
            html.matches("<tr>\n").count() + html.matches("<tr>\r\n").count(),
            550
        );
    }

    #[test]
    fn github_annotations_escapes_properties_and_data() {
        use crate::model::{Report, Summary};

        let findings = vec![
            Finding {
                rule_id: "rust/added-ignore:foo,bar".into(),
                severity: Severity::Error,
                language: Language::Rust,
                file: "tests/a,b:c%d.rs".into(),
                line: 0,
                message: "Line 1: 100%\nLine 2\r\nDone".into(),
                evidence: "#[ignore]".into(),
            },
            Finding {
                rule_id: "python/added-skip".into(),
                severity: Severity::Warning,
                language: Language::Python,
                file: "tests/test_app.py".into(),
                line: 9,
                message: "Added skip".into(),
                evidence: "@pytest.mark.skip".into(),
            },
        ];
        let report = Report {
            version: "test".into(),
            summary: Summary::from_findings(&findings, 2),
            findings,
        };
        let out = render(&report, OutputFormat::GitHubAnnotations).unwrap();
        assert_eq!(
            out,
            concat!(
                "::error file=tests/a%2Cb%3Ac%25d.rs,line=1,title=rust/added-ignore%3Afoo%2Cbar::Line 1: 100%25%0ALine 2%0D%0ADone\n",
                "::warning file=tests/test_app.py,line=9,title=python/added-skip::Added skip\n"
            )
        );
    }

    #[test]
    fn junit_escapes_xml_metacharacters_strips_control_chars_and_preserves_utf8() {
        use crate::model::{Report, Summary};

        let findings = vec![Finding {
            rule_id: "custom/xml&\"rule\"<'1'>".into(),
            severity: Severity::Error,
            language: Language::Python,
            file: "tests/日本語/a&b<\"c\">'d'.py".into(),
            line: 42,
            message: "Bad <tag> & \"quote\" 'apos'\x00\x08\x0B\x0C\x1F\tok".into(),
            evidence: "assert a < b && c > \"d\" 'e'\x07\nnext".into(),
        }];
        let report = Report {
            version: "test".into(),
            summary: Summary::from_findings(&findings, 1),
            findings,
        };
        let xml = render(&report, OutputFormat::Junit).unwrap();
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
        assert!(xml.contains("classname=\"custom/xml&amp;&quot;rule&quot;&lt;&apos;1&apos;&gt;\""));
        assert!(
            xml.contains("name=\"tests/日本語/a&amp;b&lt;&quot;c&quot;&gt;&apos;d&apos;.py:42\"")
        );
        assert!(xml
            .contains("message=\"Bad &lt;tag&gt; &amp; &quot;quote&quot; &apos;apos&apos;\tok\""));
        assert!(xml.contains(
            "assert a &lt; b &amp;&amp; c &gt; &quot;d&quot; &apos;e&apos;\nnext</failure>"
        ));
        assert!(xml
            .chars()
            .all(|c| !matches!(c, '\x00'..='\x08' | '\x0B' | '\x0C' | '\x0E'..='\x1F')));
    }

    #[test]
    fn gitlab_codequality_tracks_moved_lines_and_distinguishes_repeated_findings() {
        use crate::model::{Report, Summary};

        let first = Finding {
            rule_id: "custom/skip".into(),
            severity: Severity::Error,
            language: Language::Rust,
            file: r".\tests\café.rs".into(),
            line: 0,
            message: "Added \"skip\"\nagain".into(),
            evidence: "skip()".into(),
        };
        let mut second = first.clone();
        second.line = 7;
        let findings = vec![first, second];
        let mut report = Report {
            version: "test".into(),
            summary: Summary::from_findings(&findings, 1),
            findings,
        };
        let issues = |r: &Report| {
            let s = render(r, OutputFormat::GitLabCodeQuality).unwrap();
            serde_json::from_str::<Vec<serde_json::Value>>(&s).unwrap()
        };
        let original = issues(&report);
        assert_eq!(original[0]["location"]["path"], "tests/café.rs");
        assert_eq!(original[0]["location"]["lines"]["begin"], 1);
        assert_eq!(original[0]["description"], report.findings[0].message);
        assert_eq!(original[0]["severity"], "major");
        assert_eq!(original[1]["location"]["lines"]["begin"], 7);
        assert_ne!(original[0]["fingerprint"], original[1]["fingerprint"]);

        for f in &mut report.findings {
            f.line += 20;
            f.file = "tests/café.rs".into();
        }
        for (a, b) in original.iter().zip(issues(&report)) {
            assert_eq!(a["fingerprint"], b["fingerprint"]);
        }
        report.findings[1].severity = Severity::Warning;
        assert_eq!(issues(&report)[1]["severity"], "minor");
        report.findings[0].evidence = "another_skip()".into();
        assert_ne!(
            original[0]["fingerprint"],
            issues(&report)[0]["fingerprint"]
        );
    }

    #[test]
    fn text_clean_report_includes_scanned_file_count() {
        use crate::model::{Report, Summary};

        let report = Report {
            version: "0.18.0".into(),
            summary: Summary::from_findings(&[], 3),
            findings: vec![],
        };
        assert_eq!(
            render(&report, OutputFormat::Text).expect("render clean report"),
            "testwash: clean (0 findings across 3 file(s))\n"
        );
    }

    #[test]
    fn text_mixed_report_includes_levels_and_exact_totals() {
        use crate::model::{Report, Summary};

        let findings = vec![
            Finding {
                rule_id: "demo/error".into(),
                severity: Severity::Error,
                language: Language::Rust,
                file: "tests/first.rs".into(),
                line: 4,
                message: "first message".into(),
                evidence: "first evidence".into(),
            },
            Finding {
                rule_id: "demo/warning".into(),
                severity: Severity::Warning,
                language: Language::Rust,
                file: "tests/second.rs".into(),
                line: 8,
                message: "second message".into(),
                evidence: "second evidence".into(),
            },
        ];
        let report = Report {
            version: "0.18.0".into(),
            summary: Summary::from_findings(&findings, 3),
            findings,
        };
        assert_eq!(
            render(&report, OutputFormat::Text).expect("render mixed report"),
            concat!(
                "ERROR [demo/error] tests/first.rs:4: first message\n",
                "  first evidence\n",
                "WARN  [demo/warning] tests/second.rs:8: second message\n",
                "  second evidence\n",
                "\ntestwash: 2 finding(s) (1 error(s), 1 warning(s)) across 3 file(s)\n"
            )
        );
    }

    #[test]
    fn text_report_preserves_unicode_path_message_and_evidence() {
        use crate::model::{Report, Summary};

        let findings = vec![Finding {
            rule_id: "demo/notice".into(),
            severity: Severity::Warning,
            language: Language::Rust,
            file: "tests/日本語/café.rs".into(),
            line: 12,
            message: "Vérification réussie — テスト".into(),
            evidence: "résultat ✅".into(),
        }];
        let report = Report {
            version: "0.18.0".into(),
            summary: Summary::from_findings(&findings, 1),
            findings,
        };
        assert_eq!(
            render(&report, OutputFormat::Text).expect("render Unicode report"),
            concat!(
                "WARN  [demo/notice] tests/日本語/café.rs:12: Vérification réussie — テスト\n",
                "  résultat ✅\n",
                "\ntestwash: 1 finding(s) (0 error(s), 1 warning(s)) across 1 file(s)\n"
            )
        );
    }

    #[test]
    fn every_builtin_rule_has_a_named_outcome() {
        for rule in crate::rules::RULES {
            let bucket = outcome_bucket(rule.id);
            assert!(
                bucket != "other" && super::OUTCOME_ORDER.contains(&bucket),
                "{} has no named outcome: {bucket}",
                rule.id
            );
        }
    }

    #[test]
    fn clean_reports_omit_the_outcome_inventory() {
        let report = analyze_diff("").expect("analyze empty diff");
        assert!(format_outcome_summary(&report.findings).is_empty());
        let md = render(&report, OutputFormat::Markdown).expect("render clean report");
        assert!(!md.contains("**Test changes by outcome:**"));
    }

    #[test]
    fn custom_outcomes_are_counted_after_named_outcomes_in_any_order() {
        let finding = |id: &str| Finding {
            rule_id: id.into(),
            severity: Severity::Warning,
            language: Language::Python,
            file: "tests/test_views.py".into(),
            line: 1,
            message: "test change".into(),
            evidence: String::new(),
        };
        let mut findings = [
            finding("custom/django-skip"),
            finding("python/added-skip"),
            finding("custom/local-marker"),
        ];
        assert_eq!(outcome_bucket("custom/django-skip"), "other");
        assert_eq!(format_outcome_summary(&findings), "1 skipped · 2 other");
        findings.reverse();
        assert_eq!(format_outcome_summary(&findings), "1 skipped · 2 other");
    }

    #[test]
    fn outcome_buckets_group_all_categories_deterministically() {
        assert_eq!(outcome_bucket("rust/deleted-test"), "deleted");
        assert_eq!(outcome_bucket("diff/test-file-renamed"), "deleted");
        assert_eq!(outcome_bucket("python/added-skip"), "skipped");
        assert_eq!(outcome_bucket("rust/added-ignore-with-reason"), "skipped");
        assert_eq!(outcome_bucket("js/assertion-weakened"), "weakened");
        assert_eq!(outcome_bucket("deep/tautology-assert"), "weakened");
        assert_eq!(outcome_bucket("python/added-suppression"), "suppression");
        assert_eq!(outcome_bucket("diff/harness-modified"), "snapshot/harness");
        assert_eq!(outcome_bucket("ci/workflow-weakened"), "ci/policy");
        assert_eq!(outcome_bucket("diff/policy-weakened"), "ci/policy");
        assert_eq!(outcome_bucket("custom/team-rule"), "other");

        let findings = vec![
            Finding {
                rule_id: "ci/workflow-weakened".into(),
                severity: Severity::Warning,
                language: Language::Yaml,
                file: ".github/workflows/ci.yml".into(),
                line: 10,
                message: "m".into(),
                evidence: "e".into(),
            },
            Finding {
                rule_id: "go/deleted-test".into(),
                severity: Severity::Error,
                language: Language::Go,
                file: "a_test.go".into(),
                line: 1,
                message: "m".into(),
                evidence: "e".into(),
            },
            Finding {
                rule_id: "python/added-skip".into(),
                severity: Severity::Error,
                language: Language::Python,
                file: "test_a.py".into(),
                line: 2,
                message: "m".into(),
                evidence: "e".into(),
            },
        ];
        assert_eq!(
            format_outcome_summary(&findings),
            "1 deleted · 1 skipped · 1 ci/policy"
        );
    }

    #[test]
    fn markdown_demo_includes_scannable_outcome_inventory_above_table() {
        let report = analyze_diff(DEMO_DIFF).expect("analyze demo diff");
        let md = render(&report, OutputFormat::Markdown).expect("render markdown");
        let summary_pos = md
            .find("**Test changes by outcome:**")
            .expect("outcome summary line");
        let table_pos = md
            .find("| Level | Rule | Location | Message |")
            .expect("findings table");
        assert!(summary_pos < table_pos);
        assert!(md.contains("3 skipped"));
        assert!(md.contains("3 weakened"));
        assert!(md.contains("1 suppression"));
    }

    #[test]
    fn render_html_escapes_xss_payloads_and_keeps_strict_csp() {
        use super::{escape_html, render_html};
        use crate::model::{Report, Summary};

        let path_payload = r#"tests/<script>alert("p")</script>&'file'.rs"#;
        let msg_payload = r#"msg </pre><img src=x onerror="alert('m')">&end"#;
        let ev_payload = r#"</pre><script>alert(&#1)</script>" onclick="bad" 'q'"#;
        let rule_payload = r#"rule/<script>&"'"#;
        let report = Report {
            version: r#"0.1.0"<script>&'"#.to_owned(),
            summary: Summary {
                files_scanned: 1,
                total: 1,
                errors: 1,
                warnings: 0,
                suppressed: 0,
                baselined: 0,
            },
            findings: vec![Finding {
                rule_id: rule_payload.to_owned(),
                severity: Severity::Error,
                language: Language::Rust,
                file: path_payload.to_owned(),
                line: 7,
                message: msg_payload.to_owned(),
                evidence: ev_payload.to_owned(),
            }],
        };

        let html = render_html(&report);
        assert!(html.contains(
            r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline';">"#
        ));
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img "));
        assert!(!html.contains(r#"" onclick=""#));
        assert!(!html.contains("</pre><script>"));
        assert!(!html.contains("</pre><img"));

        assert!(html.contains(&escape_html(path_payload)));
        assert!(html.contains(&escape_html(msg_payload)));
        assert!(html.contains(&escape_html(ev_payload)));
        assert!(html.contains(&escape_html(rule_payload)));
        assert!(html.contains(&escape_html(&report.version)));
    }

    #[test]
    fn redact_evidence_removes_snippets_from_evidence_and_message_across_formats() {
        use super::{redact_evidence, render, render_hook_for, HookTarget, OutputFormat};
        use crate::model::{Report, Summary};

        let secret = "FAKE_SECRET_TOKEN_XYZ_987";
        let mut report = Report {
            version: "0.19.0".to_owned(),
            summary: Summary {
                files_scanned: 1,
                total: 2,
                errors: 2,
                warnings: 0,
                suppressed: 0,
                baselined: 0,
            },
            findings: vec![
                Finding {
                    rule_id: "python/added-suppression".to_owned(),
                    severity: Severity::Error,
                    language: Language::Python,
                    file: "tests/test_auth.py".to_owned(),
                    line: 12,
                    message: format!("Added suppression comment `# noqa # {secret}`"),
                    evidence: format!("# noqa # {secret}"),
                },
                Finding {
                    rule_id: "custom/no-secret-helper".to_owned(),
                    severity: Severity::Error,
                    language: Language::Rust,
                    file: "tests/auth.rs".to_owned(),
                    line: 5,
                    message: format!("Matched custom rule on {secret}"),
                    evidence: format!("let token = \"{secret}\";"),
                },
            ],
        };

        redact_evidence(&mut report);

        assert_eq!(report.findings[0].evidence, "[redacted]");
        assert_eq!(report.findings[1].evidence, "[redacted]");
        assert!(!report.findings[0].message.contains(secret));
        assert!(!report.findings[1].message.contains(secret));
        assert_eq!(report.findings[0].rule_id, "python/added-suppression");
        assert_eq!(report.findings[0].file, "tests/test_auth.py");
        assert_eq!(report.findings[0].line, 12);
        assert_eq!(report.summary.total, 2);
        assert_eq!(report.summary.errors, 2);

        for fmt in [
            OutputFormat::Text,
            OutputFormat::Json,
            OutputFormat::Sarif,
            OutputFormat::Html,
            OutputFormat::Markdown,
            OutputFormat::Hook,
        ] {
            let rendered = render(&report, fmt).unwrap();
            assert!(!rendered.contains(secret), "secret leaked in {fmt:?}");
        }

        let hook_claude = render_hook_for(&report, true, HookTarget::ClaudeCode).unwrap();
        assert!(!hook_claude.stderr.contains(secret));
        assert!(!hook_claude.stdout.contains(secret));
    }

    #[test]
    fn html_report_includes_print_stylesheet_polish() {
        use super::render_html;
        use crate::model::{Report, Summary};

        let report = Report {
            version: "0.21.0".into(),
            summary: Summary::from_findings(&[], 1),
            findings: vec![],
        };
        let html = render_html(&report);
        assert!(html.contains("@media print"));
        assert!(html.contains("box-shadow: none"));
        assert!(html.contains("break-inside: avoid"));
    }

    #[test]
    fn sarif_preserves_location_and_rule_index_invariants() {
        use super::render_sarif;
        use crate::model::{Report, Summary};

        let findings = vec![
            Finding {
                rule_id: "python/added-skip".into(),
                severity: Severity::Error,
                language: Language::Python,
                file: r".\tests\test_api.py".into(),
                line: 0,
                message: "skip added".into(),
                evidence: "@pytest.mark.skip".into(),
            },
            Finding {
                rule_id: "custom/local-check".into(),
                severity: Severity::Warning,
                language: Language::Rust,
                file: "tests/local.rs".into(),
                line: 14,
                message: "custom hit".into(),
                evidence: "BAD".into(),
            },
        ];
        let report = Report {
            version: "0.21.0".into(),
            summary: Summary::from_findings(&findings, 2),
            findings,
        };
        let sarif = render_sarif(&report);
        assert_eq!(sarif["version"], "2.1.0");
        let run = &sarif["runs"][0];
        let rules = run["tool"]["driver"]["rules"].as_array().unwrap();
        let results = run["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);

        let r0 = &results[0];
        let idx = r0["ruleIndex"].as_u64().expect("builtin ruleIndex") as usize;
        assert_eq!(rules[idx]["id"], r0["ruleId"]);
        let loc0 = &r0["locations"][0]["physicalLocation"];
        assert_eq!(loc0["artifactLocation"]["uri"], "tests/test_api.py");
        assert_eq!(loc0["artifactLocation"]["uriBaseId"], "%SRCROOT%");
        assert_eq!(loc0["region"]["startLine"], 1);

        let r1 = &results[1];
        assert!(
            r1.get("ruleIndex").is_none(),
            "custom rule has no driver index"
        );
        let loc1 = &r1["locations"][0]["physicalLocation"];
        assert_eq!(loc1["artifactLocation"]["uri"], "tests/local.rs");
        assert_eq!(loc1["region"]["startLine"], 14);
    }

    #[test]
    fn hook_format_escapes_newlines_and_quotes_across_all_targets() {
        use super::{render_hook_for, HookTarget};
        use crate::model::{Report, Summary};

        let tricky_msg = "line1\nline2\r\n\"quoted\" \\slash";
        let findings = vec![Finding {
            rule_id: "rust/added-ignore".into(),
            severity: Severity::Error,
            language: Language::Rust,
            file: "tests/a\"b.rs".into(),
            line: 7,
            message: tricky_msg.into(),
            evidence: "#[ignore]\nfn t() {}".into(),
        }];
        let report = Report {
            version: "0.21.0".into(),
            summary: Summary::from_findings(&findings, 1),
            findings,
        };
        for target in [HookTarget::Generic, HookTarget::Cursor, HookTarget::Copilot] {
            let out = render_hook_for(&report, true, target).expect("render hook target");
            assert!(out.stderr.is_empty(), "{target:?} unexpected stderr");
            assert_eq!(
                out.stdout.trim_end_matches('\n').matches('\n').count(),
                0,
                "{target:?} stdout must be single-line: {:?}",
                out.stdout
            );
            let parsed: serde_json::Value = serde_json::from_str(&out.stdout)
                .unwrap_or_else(|e| panic!("{target:?} stdout invalid JSON: {e}: {}", out.stdout));
            let serialized = parsed.to_string();
            assert!(
                serialized.contains("line1"),
                "{target:?} lost message: {serialized}"
            );
            assert!(
                serialized.contains("\\\"quoted\\\""),
                "{target:?} did not escape quotes: {serialized}"
            );
            assert!(
                serialized.contains("\\n"),
                "{target:?} did not escape newline: {serialized}"
            );
        }
        for target in [
            HookTarget::ClaudeCode,
            HookTarget::Codex,
            HookTarget::Gemini,
        ] {
            let out = render_hook_for(&report, true, target).expect("render text hook target");
            assert!(out.stdout.is_empty(), "{target:?} unexpected stdout");
            assert_eq!(out.exit_code, 2, "{target:?} exit code");
            assert!(out.stderr.contains(tricky_msg), "{target:?} lost message");
        }
        let aider = render_hook_for(&report, true, HookTarget::Aider).expect("render aider");
        assert!(aider.stderr.is_empty());
        assert!(aider.stdout.contains(tricky_msg));
    }

    #[test]
    fn sarif_and_json_outputs_contain_all_required_fields() {
        use super::{render, OutputFormat};
        use crate::model::{Report, Summary};

        let findings = vec![Finding {
            rule_id: "rust/deleted-test".into(),
            severity: Severity::Error,
            language: Language::Rust,
            file: "tests/core.rs".into(),
            line: 9,
            message: "Deleted Rust test `it_works`".into(),
            evidence: "fn it_works() {}".into(),
        }];
        let report = Report {
            version: "0.21.0".into(),
            summary: Summary::from_findings(&findings, 1),
            findings,
        };

        let json_str = render(&report, OutputFormat::Json).unwrap();
        let j: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        for key in ["version", "summary", "findings"] {
            assert!(j.get(key).is_some(), "json missing {key}");
        }
        for key in [
            "files_scanned",
            "total",
            "errors",
            "warnings",
            "suppressed",
            "baselined",
        ] {
            assert!(j["summary"].get(key).is_some(), "summary missing {key}");
        }

        let sarif_str = render(&report, OutputFormat::Sarif).unwrap();
        let s: serde_json::Value = serde_json::from_str(&sarif_str).unwrap();
        assert_eq!(
            s["$schema"],
            "https://json.schemastore.org/sarif-2.1.0.json"
        );
        assert_eq!(s["version"], "2.1.0");
        let run = &s["runs"][0];
        let driver = &run["tool"]["driver"];
        for key in ["name", "version", "informationUri", "rules"] {
            assert!(driver.get(key).is_some(), "driver missing {key}");
        }
        for rule in driver["rules"].as_array().unwrap() {
            for key in ["id", "name", "shortDescription", "defaultConfiguration"] {
                assert!(rule.get(key).is_some(), "rule missing {key}: {rule}");
            }
        }
    }

    #[test]
    fn junit_xml_escapes_special_chars_for_clean_and_flagged_reports() {
        use super::{format_summary_only, render, OutputFormat};
        use crate::model::{Report, Summary};

        let clean = Report {
            version: "0.23.0".into(),
            summary: Summary::from_findings(&[], 2),
            findings: vec![],
        };
        let xml_clean = render(&clean, OutputFormat::Junit).unwrap();
        assert!(xml_clean.starts_with("<?xml version=\"1.0\""));
        assert!(xml_clean.contains("failures=\"0\""));
        assert_eq!(
            format_summary_only(&clean),
            "testwash: clean (0 findings across 2 file(s))"
        );

        let findings = vec![Finding {
            rule_id: "rust/added-ignore".into(),
            severity: Severity::Error,
            language: Language::Rust,
            file: "tests/a&b.rs".into(),
            line: 5,
            message: "Added <ignore> \"attr\"".into(),
            evidence: "#[ignore]".into(),
        }];
        let flagged = Report {
            version: "0.23.0".into(),
            summary: Summary::from_findings(&findings, 1),
            findings,
        };
        let xml = render(&flagged, OutputFormat::Junit).unwrap();
        assert!(xml.contains("failures=\"1\""));
        assert!(xml.contains("tests/a&amp;b.rs:5"));
        assert!(xml.contains("&lt;ignore&gt;"));
        assert!(format_summary_only(&flagged).contains("1 skipped"));

        let hook_json = render(&flagged, OutputFormat::Hook).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&hook_json).unwrap();
        let hint = parsed["findings"][0]["remediation"]
            .as_str()
            .expect("remediation hint");
        assert!(hint.contains("skip/disable"), "unexpected hint: {hint}");
    }

    #[test]
    fn text_summary_includes_suppressed_and_baselined_counts() {
        use crate::model::{Finding, Language, Report, Severity, Summary};
        let clean = Report {
            version: "0.23.0".into(),
            summary: Summary::from_findings_with_counts(&[], 2, 1, 3),
            findings: vec![],
        };
        let clean_text = render(&clean, OutputFormat::Text).unwrap();
        assert!(
            clean_text.contains("1 suppressed by testwash:allow")
                && clean_text.contains("3 baselined"),
            "unexpected clean text summary: {clean_text}"
        );

        let findings = vec![Finding {
            rule_id: "rust/added-ignore".into(),
            severity: Severity::Error,
            language: Language::Rust,
            file: "tests/a.rs".into(),
            line: 5,
            message: "Added ignore".into(),
            evidence: "#[ignore]".into(),
        }];
        let flagged = Report {
            version: "0.23.0".into(),
            summary: Summary::from_findings_with_counts(&findings, 1, 2, 1),
            findings,
        };
        let flagged_text = render(&flagged, OutputFormat::Text).unwrap();
        assert!(
            flagged_text.contains("2 suppressed by testwash:allow")
                && flagged_text.contains("1 baselined"),
            "unexpected flagged text summary: {flagged_text}"
        );
    }
}
