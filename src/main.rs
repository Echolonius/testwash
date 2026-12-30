use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use anyhow::{bail, Context, Result};
use clap::{Parser, ValueEnum};
use testwash::analyze_diff_with_config_and_baseline;
use testwash::baseline::Baseline;
use testwash::config::{
    is_valid_rule_selector, Config, FailOn, Profile, RuleMode, DEFAULT_CONFIG_TEMPLATE,
};
use testwash::demo::DEMO_DIFF;
use testwash::output::{
    format_summary_only, redact_evidence, render, render_hook_for, HookTarget, OutputFormat,
};
use testwash::receipt::{sha256_hex, VerificationReceipt};
use testwash::rules::RULES;

const DEFAULT_MAX_DIFF_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FormatArg {
    Text,
    Json,
    Sarif,
    Html,
    Markdown,
    Hook,
    Junit,
    #[value(name = "gitlab-codequality")]
    GitLabCodeQuality,
    #[value(name = "github-annotations")]
    GitHubAnnotations,
    Ndjson,
}

impl From<FormatArg> for OutputFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Text => Self::Text,
            FormatArg::Json => Self::Json,
            FormatArg::Sarif => Self::Sarif,
            FormatArg::Html => Self::Html,
            FormatArg::Markdown => Self::Markdown,
            FormatArg::Hook => Self::Hook,
            FormatArg::Junit => Self::Junit,
            FormatArg::GitLabCodeQuality => Self::GitLabCodeQuality,
            FormatArg::GitHubAnnotations => Self::GitHubAnnotations,
            FormatArg::Ndjson => Self::Ndjson,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum HookTargetArg {
    Generic,
    ClaudeCode,
    Codex,
    Gemini,
    Cursor,
    Copilot,
    Aider,
}

impl From<HookTargetArg> for HookTarget {
    fn from(value: HookTargetArg) -> Self {
        match value {
            HookTargetArg::Generic => Self::Generic,
            HookTargetArg::ClaudeCode => Self::ClaudeCode,
            HookTargetArg::Codex => Self::Codex,
            HookTargetArg::Gemini => Self::Gemini,
            HookTargetArg::Cursor => Self::Cursor,
            HookTargetArg::Copilot => Self::Copilot,
            HookTargetArg::Aider => Self::Aider,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FailOnArg {
    Error,
    Warning,
    Never,
}

impl From<FailOnArg> for FailOn {
    fn from(value: FailOnArg) -> Self {
        match value {
            FailOnArg::Error => Self::Error,
            FailOnArg::Warning => Self::Warning,
            FailOnArg::Never => Self::Never,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ProfileArg {
    Fast,
    Standard,
    Strict,
}

impl From<ProfileArg> for Profile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Fast => Self::Fast,
            ProfileArg::Standard => Self::Standard,
            ProfileArg::Strict => Self::Strict,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "testwash",
    version,
    about = "Fast, zero-LLM, cross-language test-weakening CI gate"
)]
struct Cli {
    /// Path to a unified diff file (use '-' or omit to read from stdin)
    #[arg(value_name = "DIFF_FILE")]
    diff_file: Option<PathBuf>,

    /// Base git revision for diffing (used with --head)
    #[arg(long, value_name = "REV")]
    base: Option<String>,

    /// Head git revision for diffing (defaults to HEAD when --base is set)
    #[arg(long, value_name = "REV")]
    head: Option<String>,

    /// Scan staged git changes (`git diff --cached`), ideal for pre-commit hooks
    #[arg(long)]
    staged: bool,

    /// Path to a baseline JSON file (only newly introduced findings are reported)
    #[arg(long, value_name = "PATH", conflicts_with = "write_baseline")]
    baseline: Option<PathBuf>,

    /// Write current findings to a deterministic baseline JSON file and exit 0
    #[arg(long, value_name = "PATH")]
    write_baseline: Option<PathBuf>,

    /// Output format
    #[arg(long, value_enum, default_value_t = FormatArg::Text)]
    format: FormatArg,

    /// Target agent hook schema and exit-code contract (used with --format hook)
    #[arg(long, value_enum, default_value_t = HookTargetArg::Generic)]
    hook_target: HookTargetArg,

    /// Write output atomically to a file instead of stdout
    #[arg(long, short = 'o', value_name = "PATH")]
    output: Option<PathBuf>,

    /// Redact raw code evidence and snippet-bearing messages across all output formats
    #[arg(long)]
    no_evidence: bool,

    /// Write a deterministic JSON verification receipt atomically to a file
    #[arg(long, value_name = "PATH")]
    receipt: Option<PathBuf>,

    /// Bind SHA-256 of the running testwash binary into --receipt (`binary_sha256`)
    #[arg(long)]
    receipt_bind_binary: bool,

    /// Sign --receipt offline with an OpenSSH Ed25519 private key (`ssh-keygen -Y sign` -> `<receipt>.sig`)
    #[arg(long, value_name = "KEY_PATH", requires = "receipt")]
    sign_receipt_key: Option<PathBuf>,

    /// Verify a receipt JSON file offline against an OpenSSH signature and allowed_signers file
    #[arg(long, value_name = "RECEIPT_PATH", requires_all = ["allowed_signers", "signer_identity"])]
    verify_receipt: Option<PathBuf>,

    /// Signature file path for --verify-receipt (defaults to `<RECEIPT_PATH>.sig`)
    #[arg(long, value_name = "SIG_PATH")]
    signature: Option<PathBuf>,

    /// OpenSSH allowed_signers file for --verify-receipt
    #[arg(long, value_name = "PATH")]
    allowed_signers: Option<PathBuf>,

    /// Signer identity (principal) expected in --allowed-signers for --verify-receipt
    #[arg(long, value_name = "ID")]
    signer_identity: Option<String>,

    /// Immutable base/org policy TOML file; fails (exit 2) if repo config or CLI flags weaken it
    #[arg(long, value_name = "PATH")]
    policy_base: Option<PathBuf>,

    /// Path to a testwash TOML config file (defaults to ./testwash.toml if present)
    #[arg(long, value_name = "PATH", conflicts_with = "no_config")]
    config: Option<PathBuf>,

    /// Load testwash.toml / .testwash.toml from a trusted git revision (e.g. origin/main) instead of the working tree
    #[arg(long, value_name = "REV", conflicts_with_all = ["config", "no_config"])]
    config_ref: Option<String>,

    /// Ignore ./testwash.toml even if it exists
    #[arg(long)]
    no_config: bool,

    /// Scan depth profile: fast, standard, or strict (overrides config)
    #[arg(long, value_enum)]
    profile: Option<ProfileArg>,

    /// Minimum severity that causes exit code 1 (overrides config)
    #[arg(long, value_enum)]
    fail_on: Option<FailOnArg>,

    /// Fail closed (exit 1) if any diff line exceeded the 8 KiB parser cap (`diff/line-truncated`), even under --fail-on error or never
    #[arg(long)]
    fail_on_truncated: bool,

    /// Fail if error findings exceed N (overrides config)
    #[arg(long, value_name = "N")]
    max_errors: Option<usize>,

    /// Fail if warning findings exceed N (overrides config)
    #[arg(long, value_name = "N")]
    max_warnings: Option<usize>,

    /// Skip files matching glob pattern (repeatable; adds to config ignore list)
    #[arg(long = "ignore", value_name = "GLOB")]
    ignore_globs: Vec<String>,

    /// Only scan files matching glob pattern (repeatable; overrides config include list)
    #[arg(long = "include", value_name = "GLOB")]
    include_globs: Vec<String>,

    /// Disable a rule ID or wildcard like "python/*" (repeatable)
    #[arg(long = "disable-rule", value_name = "RULE")]
    disable_rules: Vec<String>,

    /// Enable a rule ID using its default severity (repeatable; overrides config)
    #[arg(long = "enable-rule", value_name = "RULE")]
    enable_rules: Vec<String>,

    /// Print all rules with their default and effective severities, then exit
    #[arg(long)]
    list_rules: bool,

    /// Print a commented starter testwash.toml config to stdout, then exit
    #[arg(long)]
    print_default_config: bool,

    /// Install or print a ready-to-use agent hook configuration for the target tool, then exit
    #[arg(long, value_enum, value_name = "TARGET")]
    install_hook: Option<HookTargetArg>,

    /// Run an offline built-in demo diff (Rust, Python, TS + one clean fix)
    #[arg(long)]
    demo: bool,

    /// Print a single stderr summary line with scan statistics
    #[arg(long)]
    stats: bool,

    /// Print only a compact outcome summary line to stderr (useful for large monorepo PRs)
    #[arg(long)]
    summary_only: bool,

    /// Run as a zero-dependency stdio MCP server (JSON-RPC 2.0)
    #[arg(long)]
    mcp: bool,

    /// Opt-in isolated verification tier: run --runner on base and head worktrees
    #[arg(long)]
    verify: bool,

    /// Explicit consent required for --verify to execute repository code
    #[arg(long)]
    allow_exec: bool,

    /// Test command to execute in base and head worktrees when using --verify
    #[arg(long, value_name = "CMD")]
    runner: Option<String>,
}

fn load_config_from_git_ref(rev: &str) -> Result<Config> {
    if rev.is_empty() {
        bail!("invalid --config-ref revision: revision cannot be empty");
    }
    if rev.starts_with('-') {
        bail!("invalid --config-ref revision `{rev}`: revisions cannot start with '-'");
    }
    // Verify the revision itself exists before checking config file paths.
    let verify = Command::new("git")
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ])
        .output()
        .context("failed to run git to verify --config-ref")?;
    if !verify.status.success() {
        bail!("invalid --config-ref revision `{rev}`: commit not found");
    }
    for name in ["testwash.toml", ".testwash.toml"] {
        let spec = format!("{rev}:{name}");
        let out = Command::new("git")
            .args(["show", &spec])
            .output()
            .with_context(|| format!("failed to run git show {spec}"))?;
        if out.status.success() {
            let text = std::str::from_utf8(&out.stdout)
                .with_context(|| format!("`{spec}` is not valid UTF-8"))?;
            return Config::from_toml_str(text)
                .with_context(|| format!("invalid config in `{spec}`"));
        }
    }
    Ok(Config::default())
}

fn load_and_merge_config(cli: &Cli) -> Result<Config> {
    let mut cfg = if cli.no_config {
        Config::default()
    } else if let Some(rev) = cli.config_ref.as_deref() {
        load_config_from_git_ref(rev)?
    } else if let Some(path) = cli.config.as_deref() {
        Config::from_file(path)?
    } else {
        Config::load_default()?
    };

    if let Some(profile) = cli.profile {
        cfg.profile = Some(profile.into());
    }
    if let Some(fail_on) = cli.fail_on {
        cfg.fail_on = Some(fail_on.into());
    }
    if let Some(max_errors) = cli.max_errors {
        cfg.max_errors = Some(max_errors);
    }
    if let Some(max_warnings) = cli.max_warnings {
        cfg.max_warnings = Some(max_warnings);
    }
    if !cli.ignore_globs.is_empty() {
        cfg.ignore.extend(cli.ignore_globs.iter().cloned());
    }
    if !cli.include_globs.is_empty() {
        cfg.include = cli.include_globs.clone();
    }
    for rule in &cli.disable_rules {
        if !is_valid_rule_selector(rule) {
            bail!("unknown rule `{rule}` in --disable-rule (run `testwash --list-rules` to see valid IDs)");
        }
        cfg.rules.insert(rule.clone(), RuleMode::Off);
    }
    for rule in &cli.enable_rules {
        if !is_valid_rule_selector(rule) {
            bail!("unknown rule `{rule}` in --enable-rule (run `testwash --list-rules` to see valid IDs)");
        }
        if rule == "*" {
            for r in RULES {
                cfg.rules.insert(
                    r.id.to_string(),
                    RuleMode::from_severity(r.default_severity),
                );
            }
        } else if let Some(prefix) = rule.strip_suffix("/*") {
            let match_prefix = format!("{prefix}/");
            for r in RULES {
                if r.id.starts_with(&match_prefix) {
                    cfg.rules.insert(
                        r.id.to_string(),
                        RuleMode::from_severity(r.default_severity),
                    );
                }
            }
        } else {
            let default_mode = RULES
                .iter()
                .find(|r| r.id == rule)
                .map(|r| RuleMode::from_severity(r.default_severity))
                .unwrap_or(RuleMode::Warning);
            cfg.rules.insert(rule.clone(), default_mode);
        }
    }

    cfg.validate()?;
    Ok(cfg)
}

/// Read lines with lossy UTF-8 conversion and a soft byte cap so binary/invalid UTF-8
/// bytes in unrelated files never crash the gate.
fn read_lossy_utf8<R: BufRead>(mut reader: R, max_bytes: usize) -> Result<String> {
    let mut out = String::new();
    let mut raw = Vec::new();
    let mut total = 0usize;

    loop {
        raw.clear();
        let n = reader
            .read_until(b'\n', &mut raw)
            .context("failed while reading diff stream")?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n);
        if total > max_bytes {
            bail!(
                "diff input exceeds {} MiB safety limit",
                max_bytes / (1024 * 1024)
            );
        }
        out.push_str(&String::from_utf8_lossy(&raw));
    }

    Ok(out)
}

fn find_git_root() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let root = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if root.is_empty() {
        None
    } else {
        Some(root)
    }
}

fn run_git_diff(args: &[&str], label: &str) -> Result<String> {
    let mut cmd = Command::new("git");
    if let Some(root) = find_git_root() {
        cmd.arg("-C").arg(root);
    }
    let mut child = cmd
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to execute `git diff`")?;

    let stdout = child
        .stdout
        .take()
        .context("failed to capture git stdout")?;
    let text = read_lossy_utf8(BufReader::new(stdout), DEFAULT_MAX_DIFF_BYTES)?;
    let output = child
        .wait_with_output()
        .context("failed to wait for `git diff`")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let hint = if stderr.contains("unknown revision")
            || stderr.contains("ambiguous argument")
            || stderr.contains("bad revision")
        {
            " (hint: in CI, set `fetch-depth: 0` on actions/checkout)"
        } else {
            ""
        };
        bail!("`{label}` failed: {}{hint}", stderr.trim());
    }
    Ok(text)
}

fn read_diff_input(cli: &Cli) -> Result<String> {
    if cli.staged {
        if cli.diff_file.is_some() || cli.base.is_some() || cli.head.is_some() {
            bail!("cannot combine --staged with a diff file path or --base/--head");
        }
        return run_git_diff(
            &[
                "diff",
                "--cached",
                "--unified=3",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
            ],
            "git diff --cached",
        );
    }

    if cli.base.is_some() || cli.head.is_some() {
        if cli.diff_file.is_some() {
            bail!("cannot combine a diff file path with --base/--head");
        }
        let base = cli
            .base
            .as_deref()
            .context("--base is required when using --head")?;
        let head = cli.head.as_deref().unwrap_or("HEAD");
        if base.trim().is_empty() {
            bail!("invalid --base revision: revision cannot be empty");
        }
        if head.trim().is_empty() {
            bail!("invalid --head revision: revision cannot be empty");
        }
        if base.starts_with('-') {
            bail!("invalid --base revision `{base}`: revisions cannot start with '-'");
        }
        if head.starts_with('-') {
            bail!("invalid --head revision `{head}`: revisions cannot start with '-'");
        }
        if base.starts_with('-') || head.starts_with('-') {
            bail!("git revision must not start with `-`");
        }
        let range = format!("{base}...{head}");
        return run_git_diff(
            &[
                "diff",
                "--unified=3",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                &range,
                "--",
            ],
            &format!("git diff {range}"),
        );
    }

    match cli.diff_file.as_deref() {
        Some(path) if path.as_os_str() != "-" => {
            let file = File::open(path)
                .with_context(|| format!("failed to open diff file `{}`", path.display()))?;
            read_lossy_utf8(BufReader::new(file), DEFAULT_MAX_DIFF_BYTES)
        }
        _ => read_lossy_utf8(BufReader::new(io::stdin()), DEFAULT_MAX_DIFF_BYTES),
    }
}

fn print_rules(cfg: &Config, format: OutputFormat) -> Result<()> {
    if matches!(format, OutputFormat::Json) {
        let mut items: Vec<serde_json::Value> = RULES
            .iter()
            .map(|rule| {
                let active = cfg.effective_rule_mode(rule.id, rule.default_severity);
                serde_json::json!({
                    "id": rule.id,
                    "name": rule.name,
                    "default_severity": rule.default_severity.as_str(),
                    "active": active.as_str(),
                    "maturity": rule.maturity().as_str(),
                    "description": rule.short_description,
                })
            })
            .collect();
        for cr in &cfg.custom_rules {
            let sev = cr.severity.unwrap_or(testwash::config::RuleMode::Warning);
            items.push(serde_json::json!({
                "id": cr.id,
                "name": cr.id,
                "default_severity": sev.as_str(),
                "active": sev.as_str(),
                "maturity": "custom",
                "description": cr.message.clone().unwrap_or_else(|| format!("Custom literal rule matching `{}`", cr.pattern)),
            }));
        }
        println!("{}", serde_json::to_string_pretty(&items)?);
        return Ok(());
    }
    println!(
        "{:<28} {:<9} {:<9} {:<12} DESCRIPTION",
        "RULE ID", "DEFAULT", "ACTIVE", "MATURITY"
    );
    for rule in RULES {
        let active = cfg.effective_rule_mode(rule.id, rule.default_severity);
        println!(
            "{:<28} {:<9} {:<9} {:<12} {}",
            rule.id,
            rule.default_severity.as_str(),
            active.as_str(),
            rule.maturity().as_str(),
            rule.short_description
        );
    }
    Ok(())
}

fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.exists() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create output directory `{}`", parent.display()))?;
    }
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("testwash.out");
    let mut attempt = 0u32;
    let (mut file, tmp_path) = loop {
        let candidate = parent.join(format!(".{file_name}.{pid}.{nanos}.{attempt}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(f) => break (f, candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 16 => {
                attempt += 1;
            }
            Err(e) => {
                return Err(e).with_context(|| {
                    format!(
                        "failed to create temp output file `{}`",
                        candidate.display()
                    )
                });
            }
        }
    };

    let write_res = (|| -> Result<()> {
        file.write_all(content.as_bytes()).with_context(|| {
            format!("failed to write temp output file `{}`", tmp_path.display())
        })?;
        file.sync_all().ok();
        drop(file);
        fs::rename(&tmp_path, path)
            .with_context(|| format!("failed to move output file to `{}`", path.display()))?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn install_hook_config(target: HookTargetArg) -> Result<()> {
    let (rel_path, event_key, matcher, command) = match target {
        HookTargetArg::ClaudeCode => (
            ".claude/settings.json",
            "PostToolUse",
            "Write|Edit|MultiEdit",
            "git diff HEAD | testwash --format hook --hook-target claude-code",
        ),
        HookTargetArg::Gemini => (
            ".gemini/settings.json",
            "AfterTool",
            "write_file|edit_file",
            "git diff HEAD | testwash --format hook --hook-target gemini",
        ),
        HookTargetArg::Cursor => (
            ".cursor/hooks.json",
            "afterFileEdit",
            "",
            "git diff HEAD | testwash --format hook --hook-target cursor",
        ),
        HookTargetArg::Codex => (
            ".codex/hooks.json",
            "PostToolUse",
            "Bash|Write|Edit",
            "git diff HEAD | testwash --format hook --hook-target codex",
        ),
        HookTargetArg::Copilot => {
            println!(
                "{{\n  \"hooks\": {{\n    \"postToolUse\": [\n      {{\n        \"type\": \"command\",\n        \"command\": \"git diff HEAD | testwash --format hook --hook-target copilot\"\n      }}\n    ]\n  }}\n}}"
            );
            return Ok(());
        }
        HookTargetArg::Aider => {
            println!(
                "# Add to .aider.conf.yml\nlint-cmd: \"git diff HEAD | testwash --format hook --hook-target aider\"\nauto-lint: true"
            );
            return Ok(());
        }
        HookTargetArg::Generic => {
            println!("git diff HEAD | testwash --format hook --hook-target generic");
            return Ok(());
        }
    };

    let path = PathBuf::from(rel_path);
    let mut root: serde_json::Value = if path.exists() {
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("failed to read existing `{rel_path}`"))?;
        serde_json::from_str(&raw)
            .with_context(|| format!("existing `{rel_path}` is not valid JSON"))?
    } else {
        serde_json::json!({})
    };

    let root_obj = root
        .as_object_mut()
        .with_context(|| format!("expected JSON object at root of `{rel_path}`"))?;
    let hooks = root_obj
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}));
    let hooks_obj = hooks
        .as_object_mut()
        .with_context(|| format!("expected `hooks` object in `{rel_path}`"))?;
    let arr = hooks_obj
        .entry(event_key)
        .or_insert_with(|| serde_json::json!([]));
    let entries = arr
        .as_array_mut()
        .with_context(|| format!("expected `hooks.{event_key}` array in `{rel_path}`"))?;

    let already_installed = entries
        .iter()
        .any(|e| e.to_string().contains("testwash --format hook"));
    if already_installed {
        eprintln!("testwash: hook already present in {rel_path}");
        return Ok(());
    }

    let entry = if matcher.is_empty() {
        serde_json::json!({
            "type": "command",
            "command": command
        })
    } else {
        serde_json::json!({
            "matcher": matcher,
            "hooks": [{ "type": "command", "command": command }]
        })
    };
    entries.push(entry);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create `{}`", parent.display()))?;
    }
    let mut rendered = serde_json::to_string_pretty(&root)?;
    rendered.push('\n');
    write_atomic(&path, &rendered)?;
    eprintln!("testwash: installed hook in {rel_path}");
    Ok(())
}

fn run() -> Result<u8> {
    let cli = Cli::parse();

    if cli.mcp {
        testwash::mcp::run_stdio()?;
        return Ok(0);
    }

    if let Some(receipt_path) = cli.verify_receipt.as_deref() {
        let sig_path = cli.signature.clone().unwrap_or_else(|| {
            let mut s = receipt_path.as_os_str().to_os_string();
            s.push(".sig");
            PathBuf::from(s)
        });
        let allowed = cli.allowed_signers.as_deref().unwrap();
        let identity = cli.signer_identity.as_deref().unwrap();
        let ok = testwash::receipt::verify_receipt_ssh(receipt_path, &sig_path, allowed, identity)?;
        if ok {
            println!("testwash: receipt signature valid ({identity})");
            return Ok(0);
        } else {
            eprintln!("testwash: receipt signature INVALID");
            return Ok(1);
        }
    }

    if cli.verify {
        let base = cli.base.as_deref().unwrap_or("HEAD~1");
        let head = cli.head.as_deref().unwrap_or("HEAD");
        let runner = cli.runner.as_deref().unwrap_or("");
        let receipt = testwash::verify::run_verify(base, head, runner, cli.allow_exec)?;
        let json = receipt.to_json_pretty()?;
        if let Some(output_path) = cli.output.as_deref() {
            write_atomic(output_path, &json)?;
        } else {
            print!("{json}");
        }
        return Ok(if receipt.regression_proven { 0 } else { 1 });
    }

    if cli.print_default_config {
        print!("{DEFAULT_CONFIG_TEMPLATE}");
        return Ok(0);
    }

    if let Some(target) = cli.install_hook {
        install_hook_config(target)?;
        return Ok(0);
    }

    let cfg = load_and_merge_config(&cli)?;
    let policy_base_sha256 = if let Some(base_path) = cli.policy_base.as_deref() {
        let base_bytes = fs::read(base_path)
            .with_context(|| format!("failed to read --policy-base `{}`", base_path.display()))?;
        let base_text = std::str::from_utf8(&base_bytes).with_context(|| {
            format!("--policy-base `{}` is not valid UTF-8", base_path.display())
        })?;
        let base_cfg = Config::from_toml_str(base_text)
            .with_context(|| format!("invalid --policy-base file `{}`", base_path.display()))?;
        cfg.enforce_monotonic_base(&base_cfg)?;
        Some(sha256_hex(&base_bytes))
    } else {
        None
    };

    if cli.list_rules {
        print_rules(&cfg, cli.format.into())?;
        return Ok(0);
    }

    let diff_text = if cli.demo {
        DEMO_DIFF.to_string()
    } else {
        read_diff_input(&cli)?
    };

    let started = cli.stats.then(std::time::Instant::now);

    if let Some(write_path) = cli.write_baseline.as_deref() {
        let report = analyze_diff_with_config_and_baseline(&diff_text, &cfg, None)?;
        let baseline = Baseline::from_findings(&report.findings);
        let json = baseline.to_json_pretty()?;
        write_atomic(write_path, &json)?;
        if let Some(t0) = started {
            let ms = t0.elapsed().as_millis();
            eprintln!(
                "testwash: stats files={} duration_ms={} findings={} suppressed={} baselined={}",
                report.summary.files_scanned,
                ms,
                report.summary.total,
                report.summary.suppressed,
                report.summary.baselined
            );
        }
        println!(
            "testwash: wrote {} baseline entr{} to {}",
            baseline.entries.len(),
            if baseline.entries.len() == 1 {
                "y"
            } else {
                "ies"
            },
            write_path.display()
        );
        return Ok(0);
    }

    let baseline_path = cli
        .baseline
        .clone()
        .or_else(|| cfg.baseline.as_ref().map(PathBuf::from));
    let baseline = match baseline_path.as_deref() {
        Some(path) => Some(Baseline::from_file(path)?),
        None => None,
    };

    let mut report = analyze_diff_with_config_and_baseline(&diff_text, &cfg, baseline.as_ref())?;
    if let Some(t0) = started {
        let ms = t0.elapsed().as_millis();
        eprintln!(
            "testwash: stats files={} duration_ms={} findings={} suppressed={} baselined={}",
            report.summary.files_scanned,
            ms,
            report.summary.total,
            report.summary.suppressed,
            report.summary.baselined
        );
    }
    let has_truncated = report
        .findings
        .iter()
        .any(|f| f.rule_id == "diff/line-truncated");
    let failed = cfg.should_fail(report.summary.errors, report.summary.warnings)
        || (cli.fail_on_truncated && has_truncated);
    if let Some(receipt_path) = cli.receipt.as_deref() {
        let mut receipt = VerificationReceipt::from_run(&cfg, &diff_text, &report, failed)?;
        if let Some(digest) = policy_base_sha256 {
            receipt = receipt.with_policy_base_sha256(digest);
        }
        if cli.receipt_bind_binary {
            let exe = std::env::current_exe()
                .context("failed to locate current executable for --receipt-bind-binary")?;
            let exe_bytes = fs::read(&exe).with_context(|| {
                format!(
                    "failed to read executable `{}` for --receipt-bind-binary",
                    exe.display()
                )
            })?;
            receipt = receipt.with_binary_sha256(sha256_hex(&exe_bytes));
        }
        let receipt_json = receipt.to_json_pretty()?;
        write_atomic(receipt_path, &receipt_json)?;
        if let Some(key_path) = cli.sign_receipt_key.as_deref() {
            testwash::receipt::sign_receipt_ssh(receipt_path, key_path)?;
        }
    }
    if cli.no_evidence {
        redact_evidence(&mut report);
    }
    if cli.summary_only {
        eprintln!("{}", format_summary_only(&report));
        return Ok(if failed { 1 } else { 0 });
    }
    if matches!(cli.format, FormatArg::Hook) {
        let h = render_hook_for(&report, failed, cli.hook_target.into())?;
        if let Some(output_path) = cli.output.as_deref() {
            write_atomic(output_path, &h.stdout)?;
        } else if !h.stdout.is_empty() {
            print!("{}", h.stdout);
        }
        if !h.stderr.is_empty() {
            eprint!("{}", h.stderr);
        }
        return Ok(h.exit_code);
    }

    let rendered = render(&report, cli.format.into())?;

    if let Some(output_path) = cli.output.as_deref() {
        write_atomic(output_path, &rendered)?;
    } else {
        print!("{rendered}");
    }

    Ok(if failed { 1 } else { 0 })
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("testwash: error: {err:#}");
            ExitCode::from(2)
        }
    }
}
