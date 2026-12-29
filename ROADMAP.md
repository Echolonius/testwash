# testwash Roadmap

`testwash` aims to stay **small, blazing fast, deterministic, zero-LLM, and effortless to audit** — while growing into a CI integrity gate that both solo maintainers and large engineering organizations can rely on.

---

## Shipped (v0.1 – v0.20.0)

- Standalone Rust binary (`~6.8 MB`) with **0 runtime dependencies**, **~4–19 ms** typical PR latency.
- **8 languages + CI YAML & runner configs:** Rust, Python, TypeScript/JavaScript, Go, Java, C#/.NET, Ruby, PHP, `.github/workflows/*.yml`, and `package.json`/`vitest`/`jest`/`pytest` configs.
- **56 toggleable rules** (including `cpp/*` full GoogleTest AST analyzer, `diff/hidden-unicode`, semantic `diff/policy-weakened`, `diff/snapshot-modified`, `diff/harness-modified`, `diff/test-file-deleted`, `diff/added-skip` for Kotlin/Swift, deterministic `--receipt` with streaming SHA-256, `strict` tautology / empty-test / `deep/mocked-subject` / `deep/early-exit-bypass` / `deep/dead-guard-or-swallow` / `deep/prod-test-env-branch` / `deep/operator-overload-in-test` checks, opt-in `agent/*` checks, broad `except`, loosened/infinite tolerances, JS alias/option/early-return/conditional skip tracking, Java/C# skip-edit hardening, deleted-file noise reduction, CI/Maven/`cargo test --exclude`/`pytest --ignore`/`norecursedirs` weakening, `diff/policy-modified`, and `diff/line-truncated`).
- **Reproducible benchmark corpus:** 105-patch manifest ([`benchmarks/manifest.json`](benchmarks/manifest.json)) — 39 checked-in adversarial patches (**39/39 caught**) + 66 SHA-256-pinned real merged OSS PRs.
- **Profiles & customization:** `--profile fast | standard | strict`, `testwash.toml`, wildcards, globs, thresholds, report-only mode, baseline/ratchet mode (`--baseline` / `--write-baseline`), inline `testwash:allow` with visible `suppressed` counts (policy/truncation rules cannot be silenced inline).
- **Outputs:** `text`, `json`, `sarif` (v2.1.0), standalone zero-JS strict-CSP `html`, PR-ready `markdown`, single-line agent `hook`, `--stats`, and an auto-generated `docs/report-preview.svg` checked in CI.
- **Install & workflow integrations:** one-line checksum-verified installers (`scripts/install.sh`, `scripts/install.ps1`), `.pre-commit-hooks.yaml` (`--staged`), and composite GitHub Action (`action.yml`).
- **Multi-OS CI & supply-chain trust:** multi-OS CI matrix, SHA256 checksums, signed Sigstore/GitHub build provenance attestations, automated GitHub + `crates.io` releases, 16-thread byte-determinism tests, deterministic fuzz/invariant tests, and [`TRANSPARENCY.md`](TRANSPARENCY.md).

---

## Near-Term (2027 Q1–Q2)

- **Package manager wrappers:** Homebrew tap, npm (`npx`), PyPI (`uvx`/`pipx`), and minimal OCI container image distributing the same checksum-verified binary.
- **Additional language analyzers:** Ruby and PHP — each isolated in `src/analyzer/<lang>.rs` *(shipped in v0.15.0)*.
- **Deeper deterministic checks:** widened matchers (`==` → `>`, `toBe` → `toBeGreaterThan`), mocked-out subjects under test, and cross-file/import alias tracking in TS/JS and Python.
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
   - Versioned JSON/SARIF schemas and documented rule-deprecation policy so enterprise CI pipelines never break unexpectedly on minor upgrades.
