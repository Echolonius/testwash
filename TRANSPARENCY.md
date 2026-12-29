# Transparency & Self-Verification Guide

<!-- testwash:transparency-policy mode=self-verified source=Cargo.toml,src/rules.rs,src/ -->

`testwash` is built to be **small, predictable, and easy to verify before you install it** — whether you are a human maintainer or an AI coding agent auditing a dependency.

This document is **self-verified automatically by `scripts/check_sync.py`** on every push and PR: rule counts, dependency boundaries, and source-file coverage cannot silently drift across agent sessions.

---

## Plain-English Guarantees

| Claim | Status | Where to verify in source |
| --- | --- | --- |
| **No network access or telemetry** | Zero HTTP/socket crates in dependencies | [`Cargo.toml`](Cargo.toml) |
| **No remote switches or opaque binary blobs** | Zero `.wasm`/`.bin`/native blobs or `include_bytes!` payloads in `src/`; no remotely unlocked modules or kill-switches | [`scripts/check_sync.py`](scripts/check_sync.py), [`src/`](src/) |
| **No LLM / AI API calls** | Pure local AST parsing via `tree-sitter` | [`src/analyzer/`](src/analyzer/) |
| **Never executes your repo's code by default** | Parses unified diff text only; opt-in `--verify` refuses to run unless `--allow-exec` is explicitly passed | [`src/diff.rs`](src/diff.rs), [`src/analyzer/`](src/analyzer/), [`src/verify.rs`](src/verify.rs) |
| **Never modifies repo files by default** | Prints to stdout; only writes if you pass `--output <path>` | [`src/main.rs`](src/main.rs) (`write_atomic`) |
| **Zero background services / lock-in** | Delete one binary (and optional `testwash.toml`) to uninstall | [`README.md`](README.md#uninstall-cleanly) |
| **Safe HTML reports** | Zero JS, zero external resources, full HTML escaping, strict CSP `default-src 'none'` | [`src/output.rs`](src/output.rs) (`render_html`, `escape_html`) |
| **Deterministic parallel runs** | Ordered `BTreeMap` matching + total sort order; verified across 16 threads | [`src/analyzer/mod.rs`](src/analyzer/mod.rs), [`src/lib.rs`](src/lib.rs), [`tests/rigor.rs`](tests/rigor.rs) |
| **Safe input limits** | Streaming reader with 64 MiB cap and lossy UTF-8 handling | [`src/main.rs`](src/main.rs) (`read_lossy_utf8`) |
| **No silent config typos** | `#[serde(deny_unknown_fields)]` + strict rule ID validation | [`src/config.rs`](src/config.rs) (`Config::validate`) |

---

## 60-Second Self-Check (Humans & AI Agents)

Run these commands from a fresh clone or release download to confirm `testwash` behaves exactly as documented:

### 1. Verify a downloaded release binary
```bash
# Compare the downloaded archive against the published SHA256 checksums
sha256sum -c SHA256SUMS.txt

# Verify the binary was built directly by GitHub Actions in Echolonius/testwash
gh attestation verify testwash-linux-x86_64.tar.gz --repo Echolonius/testwash
```
On Windows PowerShell:
```powershell
Get-FileHash testwash-windows-x86_64.zip -Algorithm SHA256
# Compare with SHA256SUMS.txt
```

### 2. Inspect dependencies (confirm zero networking / crypto-mining / telemetry)
```bash
# Dependencies are limited to: anyhow, clap, serde, serde_json, toml, tree-sitter*
cat Cargo.toml
```

### 3. Run the built-in tests and offline demo
```bash
cargo test --all-targets
cargo run -- --demo
cargo run -- --list-rules
cargo run -- --print-default-config
```

### 4. Inspect the exact source behind every behavior
- **CLI, stdin/file reading, atomic output, exit codes (`0`/`1`/`2`):** [`src/main.rs`](src/main.rs)
- **Public library entry point & deterministic sorting:** [`src/lib.rs`](src/lib.rs)
- **Core data models & findings:** [`src/model.rs`](src/model.rs)
- **Unified diff parser (spaces in paths, generated/lockfile skips):** [`src/diff.rs`](src/diff.rs)
- **Config, wildcards, globs, thresholds:** [`src/config.rs`](src/config.rs)
- **Baseline / ratchet matching (deterministic, line-number independent):** [`src/baseline.rs`](src/baseline.rs)
- **Rule catalog (64 rules across 11 languages + CI YAML + runner configs + deep + agent + diff hygiene):** [`src/rules.rs`](src/rules.rs)
- **Analyzer orchestration & cross-file move cancellation:** [`src/analyzer/mod.rs`](src/analyzer/mod.rs)
- **Language & domain analyzers:** [`rust.rs`](src/analyzer/rust.rs), [`python.rs`](src/analyzer/python.rs), [`js.rs`](src/analyzer/js.rs), [`go.rs`](src/analyzer/go.rs), [`java.rs`](src/analyzer/java.rs), [`csharp.rs`](src/analyzer/csharp.rs), [`fluent.rs`](src/analyzer/fluent.rs), [`cases.rs`](src/analyzer/cases.rs), [`ruby.rs`](src/analyzer/ruby.rs), [`php.rs`](src/analyzer/php.rs), [`cpp.rs`](src/analyzer/cpp.rs), [`kotlin.rs`](src/analyzer/kotlin.rs), [`swift.rs`](src/analyzer/swift.rs), [`cases.rs`](src/analyzer/cases.rs), [`ci.rs`](src/analyzer/ci.rs), [`deep.rs`](src/analyzer/deep.rs), [`aliases.rs`](src/analyzer/aliases.rs), [`agent_config.rs`](src/analyzer/agent_config.rs)
- **Semantic policy diff & deterministic receipt:** [`src/policy_diff.rs`](src/policy_diff.rs), [`src/receipt.rs`](src/receipt.rs), [`schemas/receipt.schema.json`](schemas/receipt.schema.json), [`schemas/report.schema.json`](schemas/report.schema.json)
- **Output renderers (`text`, `json`, `sarif`, `html`, `markdown`, `hook` + `--hook-target`):** [`src/output.rs`](src/output.rs)
- **Stdio MCP server (zero-dep, offline):** [`src/mcp.rs`](src/mcp.rs)
- **Opt-in isolated worktree verifier (refuses without `--allow-exec`):** [`src/verify.rs`](src/verify.rs)
- **CI-only workflows (never affect the offline binary):** `.github/workflows/ci.yml`, `release.yml`, `scorecard.yml`, and opt-in secret-gated `codex-review.yml`
- **Built-in offline demo diff:** [`src/demo.rs`](src/demo.rs)

---

## External Process Calls

1. **Default static scan (`--base`, `--head`, `--staged`):** invokes only `git` (`git rev-parse --show-toplevel` and `git diff` with `--no-ext-diff --no-textconv --no-color` so repo git config cannot hijack it to run arbitrary external commands).
2. **Stdin, patch file, `--demo`, and `--mcp`:** invoke **zero** external commands.
3. **Opt-in `--verify` ([`src/verify.rs`](src/verify.rs)):** creates temporary `git worktree` checkouts and runs the user-supplied test runner command — strictly **refused unless `--allow-exec` is explicitly passed**.

---

## Distribution & Identity Scope

`testwash` intentionally publishes releases **only through GitHub-native, OIDC-authenticated channels**:

- **GitHub Releases** (`SHA256SUMS.txt` + signed Sigstore/GitHub build provenance attestations)
- **Composite GitHub Action** (`Echolonius/testwash`)
- **Homebrew formula** ([`Formula/testwash.rb`](Formula/testwash.rb))
- **MCP Registry metadata** ([`server.json`](server.json), authenticated via GitHub OIDC)

Third-party package registries that require attaching an external, deliverable personal email address to maintainer accounts (such as **npm** and **PyPI**) are **intentionally not used** for automated publishing. Keeping release distribution pinned to a single, auditable, OIDC-verified root of trust:

- **Eliminates long-lived third-party publish tokens** (reducing account-takeover and secret-sprawl risk for a security/integrity gate).
- **Reduces identity-linked supply-chain surface** (keeps personal email metadata out of public third-party registries and package tarballs).
- **Aligns with verifiable AI-assisted development** (every official binary is reproducible from this repository, paired with `SHA256SUMS.txt`, and verifiable via `gh attestation verify`).

Source wrappers under `wrappers/` remain available in the repository for anyone who prefers building or vendoring locally.

---

## Known Limitations (Honest Scope)

- `testwash` is a **static diff guardrail**, not a test runner or security scanner. It does not execute your tests or prove runtime correctness.
- Diff-only cross-file alias tracking (`src/analyzer/aliases.rs`) catches skip helpers added in the same PR diff; unchanged helper definitions outside the diff are not read from disk.
- Non-trivial assertion rewrites (e.g., `assert x == 1` → `assert x > 0`) are reported as removed assertions rather than paired weakenings.
- Legitimate changes (such as cross-platform `skipif` with a clear reason, or removing a test for a deleted feature) may still raise a warning for human review.

---

## Automated Drift Enforcement

`scripts/check_sync.py` runs in CI on every push and pull request without relying on agent memory. It fails immediately if:
- The rule count in `src/rules.rs` drifts from `TRANSPARENCY.md`, `README.md`, `ROADMAP.md`, `docs/STATUS.md`, or `docs/index.html`.
- Any `.rs` file under `src/` or `src/analyzer/` is missing from the source map above.
- An unexpected networking/HTTP crate appears in `[dependencies]` of `Cargo.toml`.
- Any opaque binary/WASM blob (`.wasm`, `.bin`, `.dll`, `.so`, `.dylib`) or `include_bytes!` call appears under `src/`.
- The canonical marker (`testwash:transparency-policy`) is removed from `TRANSPARENCY.md` or `AGENTS.md`.
