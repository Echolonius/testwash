# AGENTS.md

`testwash` is a fast, zero-LLM, cross-language test-weakening CI gate written in Rust using `tree-sitter`.

## Verification Gate

Run before committing any code change:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked --all-targets
python3 scripts/gen_report_preview.py --check
python3 benchmarks/run.py --bin target/debug/testwash
```

On Windows with the GNU toolchain, prefix Cargo commands with `+stable-x86_64-pc-windows-gnu`.

## Architecture

- Language analyzers live in `src/analyzer/<lang>.rs` (`rust`, `python`, `js`, `go`, `java`, `csharp`, `ruby`, `php`, `ci`).
- Diff hygiene and semantic policy checks live in `src/diff.rs`, `src/policy_diff.rs`, and `src/lib.rs`.
- Output renderers (including AI-agent hook targets) live in `src/output.rs`.
- Deterministic SHA-256 verification receipts live in `src/receipt.rs` and `schemas/receipt.schema.json`.
- Adversarial benchmark patches live in `benchmarks/adversarial/` and are pinned in `benchmarks/manifest.json`.

## Integrity Rules

- Never weaken, skip, or delete tests to make CI pass.
- Never add `continue-on-error: true` to test jobs to mask runner timeouts or failures; macOS tests live in their own strictly blocking workflow (`.github/workflows/macos.yml`) with a dedicated badge in `README.md` so GitHub macOS queue waits don't obscure Linux/Windows `CI` status.
- Never silence `diff/policy-modified`, `diff/policy-weakened`, or `diff/line-truncated` with inline `testwash:allow` comments.
- Keep `docs/STATUS.md`, `ROADMAP.md`, and `benchmarks/README.md` counts aligned with `benchmarks/manifest.json`.

## Language & Translation Contract

<!-- testwash:i18n primary=en secondary=ja scope=top20 policy=translate-prose-preserve-identifiers -->

- Canonical repo language is English (`en`); secondary priority is Japanese (`ja`). See [`docs/I18N.md`](docs/I18N.md).
- Do not duplicate docs into 20 manual translations—translate prose at read/output time while preserving exact identifiers (`rule_id`, CLI flags, paths, code, SHAs) verbatim (`translate="no"`).
- `scripts/check_sync.py` enforces this marker and keeps `docs/index.html` synced with `Cargo.toml` and `benchmarks/manifest.json`.

## Transparency Contract

<!-- testwash:transparency-policy mode=self-verified source=Cargo.toml,src/rules.rs,src/ -->

- Never rely on agent memory to keep `TRANSPARENCY.md` accurate: `scripts/check_sync.py` automatically verifies every `.rs` file under `src/` is mapped, the rule count matches `src/rules.rs`, and no unexpected HTTP/network crates enter `[dependencies]` in `Cargo.toml`.

## External OSS & Docs Judgment (Cross-Device Persistence)

- **Always read the target repo's `CONTRIBUTING.md` first** before opening any external issue or PR — check CLA requirements, issue-first / RFC expectations, PR templates, and any AI-assisted-development disclosure rules. Never open an unsolicited PR before an issue is discussed and welcomed.
- **Lead with honest read-only scans:** evaluate recent merged PRs read-only and report exact results (including clean/zero-finding PRs and known limitations). Prefer unifying with existing CI jobs (e.g., `$GITHUB_STEP_SUMMARY`) over proposing extra workflow files.
- **Progressive disclosure in docs & UI:** keep top-of-page layouts clean (don't stack reactive edits above the fold). Evaluate the full `README.md` before editing; lead with scannable high-level outcomes and let readers drill deeper as needed.
- **Windows Python tip:** if bare `python` / `python3` hits the Windows Store stub, check `uv` installs under `%APPDATA%\uv\python\` (or `~\.local\bin\python*.exe`) before skipping Python verification scripts.

## Promotion, Distribution & Session-Continuity Pre-Handler (DO NOT SKIP)

Read this before suggesting roadmap, growth, release, or CI changes in **any** new CLI thread, Gemini desktop app, or Antigravity desktop app session:

- **No Show HN or manual promo posts:** Do **not** suggest, plan, or draft Show HN posts, Reddit/X/HN teardowns, or marketing campaigns that require the operator to manually post or manage threads. Only act on distribution channels that are 100% autonomous via existing GitHub credentials/PRs.
- **No email/account sign-ups:** Never ask the operator to create accounts, verify emails, or submit manual forms for directories/marketplaces. GitHub-native PRs and zero-auth automation only.
- **macOS runner decision (`macos-15-intel`):** Do **not** revert `.github/workflows/macos.yml` or `.github/workflows/release.yml` to `macos-latest` / `macos-15` (arm64 hits GitHub's 15-minute acquisition timeout under capacity constraints), `macos-14` (retired/unsupported), or `macos-26-intel` (hung in `Set up job` on real CI runs). Both workflows intentionally run on **`macos-15-intel`** (with `release.yml` cross-compiling `aarch64-apple-darwin`).
- **Rule expansion posture:** Keep expanding rules incrementally where backed by real-world FP/recall evidence and unit/integration tests; do not impose an arbitrary freeze.
- **Hall of Fame / public scoreboards:** Keep any future showcase or scoreboard strictly clean, regulated, minimal, and hard-cut — never add noisy or unrequested badge spam.
- **Homebrew tap sync:** `Echolonius/homebrew-tap` mirrors `Formula/testwash.rb`; `.github/workflows/release.yml` handles automated sync via the `HOMEBREW_TAP_TOKEN` secret when configured.
