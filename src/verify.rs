use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::receipt::sha256_hex;

pub const VERIFY_SCHEMA_VERSION: u32 = 1;

/// Deterministic proof receipt produced by opt-in `testwash --verify --allow-exec`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyReceipt {
    pub schema_version: u32,
    pub tool: String,
    pub version: String,
    pub base_ref: String,
    pub head_ref: String,
    pub diff_sha256: String,
    pub runner: String,
    pub base_exit: i32,
    pub head_exit: i32,
    pub regression_proven: bool,
}

impl VerifyReceipt {
    pub fn from_exits(
        base_ref: &str,
        head_ref: &str,
        diff_text: &str,
        runner: &str,
        base_exit: i32,
        head_exit: i32,
    ) -> Self {
        Self {
            schema_version: VERIFY_SCHEMA_VERSION,
            tool: "testwash-verify".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            base_ref: base_ref.to_string(),
            head_ref: head_ref.to_string(),
            diff_sha256: sha256_hex(diff_text.as_bytes()),
            runner: runner.to_string(),
            base_exit,
            head_exit,
            regression_proven: base_exit != 0 && head_exit == 0,
        }
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        let mut s = serde_json::to_string_pretty(self)?;
        s.push('\n');
        Ok(s)
    }
}

struct WorktreeGuard {
    repo_root: PathBuf,
    path: PathBuf,
}

impl Drop for WorktreeGuard {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .args(["worktree", "remove", "--force"])
            .arg(&self.path)
            .current_dir(&self.repo_root)
            .output();
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn add_worktree(repo_root: &Path, git_ref: &str, dest: &Path) -> Result<WorktreeGuard> {
    let status = Command::new("git")
        .args(["worktree", "add", "--detach"])
        .arg(dest)
        .arg(git_ref)
        .current_dir(repo_root)
        .status()
        .with_context(|| format!("failed to spawn git worktree add for `{git_ref}`"))?;
    if !status.success() {
        bail!(
            "git worktree add failed for `{git_ref}` (exit {:?})",
            status.code()
        );
    }
    Ok(WorktreeGuard {
        repo_root: repo_root.to_path_buf(),
        path: dest.to_path_buf(),
    })
}

fn run_runner_in(dir: &Path, runner: &str) -> Result<i32> {
    #[cfg(windows)]
    let status = Command::new("cmd")
        .args(["/C", runner])
        .current_dir(dir)
        .status()
        .with_context(|| format!("failed to execute runner `{runner}`"))?;
    #[cfg(not(windows))]
    let status = Command::new("sh")
        .args(["-c", runner])
        .current_dir(dir)
        .status()
        .with_context(|| format!("failed to execute runner `{runner}`"))?;
    Ok(status.code().unwrap_or(1))
}

/// Run the opt-in isolated verification tier in ephemeral git worktrees for `base` and `head`.
/// Never runs unless the caller explicitly sets `allow_exec = true`.
pub fn run_verify(
    base_ref: &str,
    head_ref: &str,
    runner: &str,
    allow_exec: bool,
) -> Result<VerifyReceipt> {
    if !allow_exec {
        bail!("--verify executes repository code; pass --allow-exec to confirm explicit consent");
    }
    if runner.trim().is_empty() {
        bail!("--verify requires a non-empty --runner <CMD>");
    }
    if base_ref.starts_with('-') || head_ref.starts_with('-') {
        bail!("--verify git revisions must not start with `-`");
    }

    let root_out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("failed to run git rev-parse --show-toplevel")?;
    if !root_out.status.success() {
        bail!("--verify must be run inside a git repository");
    }
    let repo_root = PathBuf::from(String::from_utf8_lossy(&root_out.stdout).trim());

    let diff_out = Command::new("git")
        .args([
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            base_ref,
            head_ref,
            "--",
        ])
        .current_dir(&repo_root)
        .output()
        .context("failed to run git diff for verify receipt")?;
    if !diff_out.status.success() {
        bail!("git diff failed between `{base_ref}` and `{head_ref}`");
    }
    let diff_text = String::from_utf8_lossy(&diff_out.stdout);

    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_base = std::env::temp_dir().join(format!("testwash-verify-base-{pid}-{nanos}"));
    let tmp_head = std::env::temp_dir().join(format!("testwash-verify-head-{pid}-{nanos}"));

    let _g_base = add_worktree(&repo_root, base_ref, &tmp_base)?;
    let _g_head = add_worktree(&repo_root, head_ref, &tmp_head)?;

    let base_exit = run_runner_in(&tmp_base, runner)?;
    let head_exit = run_runner_in(&tmp_head, runner)?;

    Ok(VerifyReceipt::from_exits(
        base_ref, head_ref, &diff_text, runner, base_exit, head_exit,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_without_allow_exec() {
        let err = run_verify("HEAD~1", "HEAD", "echo ok", false).unwrap_err();
        assert!(err.to_string().contains("--allow-exec"));
    }

    #[test]
    fn receipt_marks_regression_proven_only_when_base_fails_and_head_passes() {
        let proven = VerifyReceipt::from_exits("base", "head", "diff", "pytest", 1, 0);
        assert!(proven.regression_proven);
        let json = proven.to_json_pretty().unwrap();
        assert!(json.contains("\"regression_proven\": true"));

        let not_proven = VerifyReceipt::from_exits("base", "head", "diff", "pytest", 0, 0);
        assert!(!not_proven.regression_proven);
    }

    #[test]
    fn refuses_empty_or_whitespace_runner() {
        for runner in ["", "   \t\n"] {
            let err = run_verify("HEAD~1", "HEAD", runner, true).unwrap_err();
            assert!(
                err.to_string().contains("--runner"),
                "unexpected error for {runner:?}: {err}"
            );
        }
    }

    #[test]
    fn refuses_option_like_git_revisions() {
        for (base, head) in [
            ("--exec=echo", "HEAD"),
            ("-c", "HEAD"),
            ("HEAD", "-n"),
            ("HEAD", "--upload-pack=sh"),
        ] {
            let err = run_verify(base, head, "echo ok", true).unwrap_err();
            assert!(
                err.to_string().contains("must not start with `-`"),
                "({base}, {head}): {err}"
            );
        }
    }

    #[test]
    fn refuses_unresolvable_revisions_without_running_command() {
        let err = run_verify(
            "definitely-nonexistent-ref-testwash-105",
            "HEAD",
            "exit 99",
            true,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("git diff failed"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn receipt_is_not_proven_when_head_fails_and_hashes_diff() {
        let head_failed = VerifyReceipt::from_exits("base", "head", "abc", "cargo test", 0, 1);
        assert!(!head_failed.regression_proven);
        let both_failed = VerifyReceipt::from_exits("base", "head", "abc", "cargo test", 1, 1);
        assert!(!both_failed.regression_proven);

        let same = VerifyReceipt::from_exits("base", "head", "abc", "cargo test", 1, 0);
        assert_eq!(head_failed.diff_sha256, same.diff_sha256);
        let json = same.to_json_pretty().unwrap();
        assert!(json.ends_with('\n'));
        assert!(json.contains("\"schema_version\": 1"));
    }
}
