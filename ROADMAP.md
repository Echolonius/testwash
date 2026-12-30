# testwash Roadmap

`testwash` aims to stay **small, blazing fast, deterministic, zero-LLM, and effortless to audit** — while growing into a CI integrity gate that both solo maintainers and large engineering organizations can rely on.

---

## Shipped (v0.1 – v0.25.0)

- Standalone Rust binary (`~6.8 MB`) with **0 runtime dependencies**, **~4–19 ms** typical PR latency.
- **11 AST languages + CI YAML & runner configs:** Rust, Python, TypeScript/JavaScript, Go, Java, C#/.NET, Ruby, PHP, C++ (GoogleTest), Kotlin, Swift, `.github/workflows/*.yml`, Bazel `BUILD`/`BUILD.bazel`, and `package.json`/`vitest`/`jest`/`pytest` configs.
- **64 toggleable rules** (including `cpp/*` full GoogleTest AST analyzer, `diff/hidden-unicode`, semantic `diff/policy-weakened`, `diff/snapshot-modified`, `diff/harness-modified`, `diff/test-file-deleted`, `diff/added-skip` for Kotlin/Swift, deterministic `--receipt` with streaming SHA-256, `strict` tautology / empty-test / `deep/mocked-subject` / `deep/early-exit-bypass` / `deep/dead-guard-or-swallow` / `deep/prod-test-env-branch` / `deep/operator-overload-in-test` checks, opt-in `agent/*` checks, broad `except`, loosened/infinite tolerances, JS alias/option/early-return/conditional skip tracking, Java/C# skip-edit hardening, deleted-file noise reduction, CI/Maven/`cargo test --exclude`/`pytest --ignore`/`norecursedirs` weakening, `diff/policy-modified`, and `diff/line-truncated`).
- **Reproducible benchmark corpus:** 105-patch manifest ([`benchmarks/manifest.json`](benchmarks/manifest.json)) — 39 checked-in adversarial patches (**39/39 caught**) + 66 SHA-256-pinned real merged OSS PRs.
- **Profiles & customization:** `--profile fast | standard | strict`, `testwash.toml`, wildcards, globs, thresholds, report-only mode, baseline/ratchet mode (`--baseline` / `--write-baseline`), inline `testwash:allow` with visible `suppressed` counts (policy/truncation rules cannot be silenced inline).
- **Outputs:** `text`, `json`, `ndjson`, `sarif` (v2.1.0), `gitlab-codequality`, `github-annotations`, `junit`, standalone zero-JS strict-CSP `html`, PR-ready `markdown`, single-line agent `hook`, `--stats`, and an auto-generated `docs/report-preview.svg` checked in CI.
- **Install & workflow integrations:** one-line checksum-verified installers (`scripts/install.sh`, `scripts/install.ps1`), `.pre-commit-hooks.yaml` (`--staged`), and composite GitHub Action (`action.yml`).
- **Multi-OS CI & supply-chain trust:** multi-OS CI matrix, SHA256 checksums, signed Sigstore/GitHub build provenance attestations, automated GitHub + `crates.io` releases, 16-thread byte-determinism tests, deterministic fuzz/invariant tests, and [`TRANSPARENCY.md`](TRANSPARENCY.md).

---

## Near-Term (2027 Q1–Q2)

- **Package manager wrappers:** Homebrew tap, npm (`npx`), PyPI (`uvx`/`pipx`), and minimal OCI container image distributing the same checksum-verified binary.
- **Additional language analyzers:** Ruby and PHP — each isolated in `src/analyzer/<lang>.rs` *(shipped in v0.15.0)*.
- **Deeper deterministic checks:** mocked-out subjects under test and cross-file/import alias tracking in TS/JS and Python (widened matchers / `deep/inequality-loosening` shipped in `v0.24.0`).
- **Continued benchmark growth:** add real-world PRs whenever a bug or false positive turns up in the wild.
- **Self-tamper rule hardening (high-signal, low-noise):**
  - Baseline already shipped: `diff/policy-modified` (non-suppressible for `testwash.toml` and baseline JSON files) and `ci/workflow-weakened` (`continue-on-error: true`, `if: false`, `|| true`, `set +e`, `--passWithNoTests`, `--collect-only`, `--no-run`, `go test -run ^$`).
  - Design principle: avoid noisy hard-fails on legitimate config/CI refactors. Prefer **semantic weakening checks** (e.g., comparing deleted vs. added policy thresholds, `report_only` flips, broadened `ignore`/`allow` globs, or lowered fail levels) over raw file-touched errors.
  - Use **warn / review-tag semantics** by default for ambiguous edits (pair well with `CODEOWNERS` review on policy files), reserving **non-suppressible hard-fails** for unambiguous bypasses (inline `testwash:allow` must never silence `diff/policy-modified` or `diff/line-truncated`).
  - Documented exclusions: formatting/comment-only edits, tightening a rule (e.g., `warn` → `error`), and removing entries from a baseline should stay clean.
- **Process-verification positioning:** position `testwash` explicitly as a **deterministic agent-diff gate** — catching silent test/CI weakening in ~4–19 ms with zero LLM calls, complementing (not replacing) runtime test execution and human review.
- **Optional future agentic manifest / MCP checks (opt-in):** explore isolated, opt-in rules for agent/MCP manifests (e.g., unpinned external skill/MCP server refs, overly broad tool scopes, or newly added wildcard permissions in PR diffs), strictly off by default until benchmarked for low noise.

---

## Long-Term Enterprise Goals (v1.0+)

These are deliberate, multi-month investments that make `testwash` trustworthy for major organizations without sacrificing its zero-bloat core:

1. **Org-Wide Policy Packs & Baseline/Ratchet Mode**
   - Shared central `testwash.toml` inheritance across dozens or hundreds of repositories.
   - Optional baseline mode: enforce zero *new* test weakening on legacy codebases while gradually burning down old skips/ignores.
2. **Signed Checksum / Provenance & Reproducible Builds**
   - Build-provenance attestations (Sigstore / SLSA) on every release binary so security teams can cryptographically verify exact build origin.
   - Pin-friendly Docker/OCI minimal scratch image for air-gapped CI runners.
3. **Deeper Static Semantic Checks (Still Deterministic, Zero LLM)**
   - Cross-file/import alias tracking in TS/JS and Python.
   - Detect mocked-out subjects under test (e.g., replacing a real call with a stub returning a hardcoded value) and widened matchers (`toBe` → `toBeGreaterThan`, `==` → `in`).
4. **Optional Opt-In Verification Tier (`testwash verify`)**
   - Completely separate from the default ~15 ms static gate: optionally run *only the changed tests* against `base` vs `head` inside an isolated runner to prove a regression test fails before the fix and passes after.
5. **Developer Workflow Integrations**
   - First-class `pre-commit` hook definition (`.pre-commit-hooks.yaml`).
   - Homebrew tap (`brew install`) and npm/PyPI thin wrapper packages distributing the same checksum-verified binary.
   - Optional SARIF / Code Scanning deep links and clean editor diagnostics.
6. **Public Stability Contract & SemVer Guarantees**
   - Shipped in [`docs/STABILITY.md`](docs/STABILITY.md); paired with [`docs/COMPLIANCE.md`](docs/COMPLIANCE.md) and [`docs/EMBEDDING.md`](docs/EMBEDDING.md).

---

## Guiding Direction (Adaptive, Not Rigid)

This section exists to orient future contributors and agent sessions without locking the repo into a stale checklist as AI coding tools evolve:

- **Core invariants to protect:** offline, zero-LLM, deterministic, fast (`~4–10 ms` p50), MIT-licensed, zero network/async deps in `Cargo.toml`, full SHA/digest pinning, and non-suppressible policy/integrity checks (`diff/policy-modified`, `diff/policy-weakened`, `diff/line-truncated`, `diff/hidden-unicode`).
- **Evaluate every new rule against real PRs first:** use rule maturity tiers (`stable` / `beta` / `experimental` in `--list-rules`). Promote a rule only after real-world OSS PR benchmarks prove low false positives; retire or tighten noisy rules instead of accumulating lint spam.
- **Follow actual failure modes, not yesterday's skips:** as models get stronger, simple skips fade and subtler reward-hacking dominates (build-graph/Bazel/CI changes, helper indirection, mocked subjects, expected-value rewrites, agent config weakening across `.codex/`, `.gemini/`, `.claude/`).
- **Keep embedding friction near zero:** prioritize clean Rust library APIs, deterministic stdin→JSON/SARIF/receipt contracts, and native agent hooks over monolithic platform features.
- **Open high-leverage frontiers (pick based on current demand & benchmark signal):**
  - Full AST parity for remaining ecosystems (Dart) following the `src/analyzer/cpp.rs` pattern (Kotlin and Swift shipped).
  - Larger automated real-world FP/recall corpus (500–1,000+ PRs across diverse repos).
  - Promoting `cpp/*` from `beta` to `stable` once validated across more C++ repos (e.g., `abseil`, `googletest`, `protobuf`, `grpc`).
  - Syncing `Formula/testwash.rb` checksums after each tagged release publishes `SHA256SUMS.txt`.
  - Versioned JSON/SARIF schemas and documented rule-deprecation policy so enterprise CI pipelines never break unexpectedly on minor upgrades.
