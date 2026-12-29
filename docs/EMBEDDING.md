# Embedding `testwash`

`testwash` is MIT-licensed, offline, deterministic, and built with zero runtime network or LLM dependencies. Large engineering organizations can embed it directly in three ways without operating a service.

## 1. As a Rust Library Crate

Add `testwash` as a vendored/pinned crate dependency and invoke the pure analysis API directly on a unified diff string:

```rust
use std::path::Path;
use testwash::config::Config;
use testwash::{analyze_diff_with_config_and_baseline, baseline::Baseline};

let base_cfg = Config::from_file(Path::new("org-base.toml"))?;
let repo_cfg = Config::from_file(Path::new("testwash.toml"))?;
repo_cfg.enforce_monotonic_base(&base_cfg)?; // fails if repo weakens org policy

let report = analyze_diff_with_config_and_baseline(diff_text, &repo_cfg, None::<&Baseline>)?;
```

- Pure in-memory analysis (`&str` → `Report`), deterministic sorting, safe for parallel execution across threads.
- No filesystem writes, no environment-variable surprises, no network calls.
- Vendored offline builds work out of the box (`cargo vendor` + `cargo build --locked --offline --release`).

## 2. As a Deterministic Subprocess (Tricorder / Critique / Cloud Build / Presubmit)

Pipe any unified diff into `testwash` on stdin and consume machine-readable JSON or SARIF 2.1.0 on stdout:

```sh
git diff --unified=3 origin/main...HEAD | testwash \
  --config testwash.toml \
  --policy-base /etc/testwash/org-base.toml \
  --fail-on error \
  --fail-on-truncated \
  --no-evidence \
  --receipt /tmp/testwash-receipt.json \
  --receipt-bind-binary \
  --format sarif
```

- **Exit codes:** `0` clean, `1` policy gate failed (or `--fail-on-truncated`), `2` operational/policy-weakening error (or agent block for `claude-code` / `codex` / `gemini` / `cursor`).
- **Schemas:** [`schemas/report.schema.json`](../schemas/report.schema.json) and [`schemas/receipt.schema.json`](../schemas/receipt.schema.json).
- **Ready-made examples:** [`examples/cloudbuild.yaml`](../examples/cloudbuild.yaml), [`examples/PRESUBMIT.py`](../examples/PRESUBMIT.py), [`examples/configs/bazel-monorepo.toml`](../examples/configs/bazel-monorepo.toml).

### Google Cloud Build with Bazel

1. Copy the [Bazel preset](../examples/configs/bazel-monorepo.toml) to `testwash.toml` at the repository root. It ignores Bazel output trees and treats weakened build rules as errors.
2. Start with [cloudbuild.yaml](../examples/cloudbuild.yaml). Use a pinned builder with Bash, Git and `testwash` on `PATH`. The checkout must include `HEAD`, `_BASE_REF` (default `origin/main`) and their merge base.
3. Keep the diff and empty-diff check. Replace the final `testwash` and `echo` commands in the step with this block. [Cloud Build passes `$$` through as a single `$`](https://docs.cloud.google.com/build/docs/configuring-builds/substitute-variable-values) for Bash.

```bash
BUILD_LOG=/workspace/testwash.log
status=0
testwash --config testwash.toml --fail-on error --fail-on-truncated \
  --format sarif --stats < /workspace/pr.diff > /workspace/testwash.sarif \
  2> "$$BUILD_LOG" || status=$$?
cat "$$BUILD_LOG" >&2
exit "$$status"
```

`--stats` sends the scan summary to stderr. The step saves it in `$BUILD_LOG` and prints it even when the gate fails. Standard output stays separate in `/workspace/testwash.sarif`, and the step returns the original exit code.

## 3. As an MCP Server or Native Agent Hook

- **MCP (stdio JSON-RPC):** run `testwash --mcp` to expose diff checking and rule listing over stdin/stdout with zero sockets.
- **Native agent hooks:** `--format hook --hook-target <gemini|codex|claude-code|cursor|copilot|aider>` (see [`docs/HOOKS.md`](HOOKS.md)).
  - Drop-in configs: [`examples/gemini-settings.json`](../examples/gemini-settings.json), [`examples/codex-hooks.json`](../examples/codex-hooks.json).

## Reviewer Quick-Check

| Question | Answer |
| --- | --- |
| **License** | MIT (`LICENSE`) |
| **Outbound network / telemetry** | None (`scripts/check_sync.py` asserts zero network crates in `Cargo.toml`) |
| **LLM calls** | None |
| **Output redaction** | `--no-evidence` redacts snippets & messages across all 6 formats |
| **Tamper-evident audit** | `--receipt` + `--receipt-bind-binary` + `--policy-base` + `--fail-on-truncated` |
| **Supply-chain & stability** | See [`docs/STABILITY.md`](STABILITY.md) and [`docs/COMPLIANCE.md`](COMPLIANCE.md) |
