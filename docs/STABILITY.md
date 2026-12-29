# Stability & Deprecation Contract

`testwash` is designed as a deterministic, offline CI gate for engineering teams and regulated environments. This document defines what stays stable across releases, how deprecations work, and which integrity invariants are never relaxed silently.

For exact JSON schema definitions, see [`docs/SCHEMAS.md`](SCHEMAS.md). For agent hook contracts, see [`docs/HOOKS.md`](HOOKS.md). For security reporting and supported versions, see [`SECURITY.md`](../SECURITY.md).

## 1. Versioning (SemVer)

- **Current series (`0.x.y`):**
  - **Patch (`0.x.Z`):** Bug fixes, false-positive reductions, documentation updates, and internal refactors with no breaking CLI, schema, or rule-ID changes.
  - **Minor (`0.X.0`):** New rules, additive CLI flags, additive optional JSON fields, and new preset configs. Existing required fields, exit codes, and rule IDs keep their meaning.
  - **Breaking changes in `0.x`:** Called out explicitly in [`CHANGELOG.md`](../CHANGELOG.md) under **Breaking** (and avoided unless fixing a soundness or security issue).
- **Post-`1.0` commitment:** Breaking changes to CLI flags, exit codes, checked-in schemas, or active rule IDs require a major version bump (`X.0.0`).

## 2. CLI Flags & Exit Codes

| Exit Code | Meaning |
| :---: | --- |
| `0` | Clean, or findings stayed within configured thresholds (`--fail-on`, `--max-errors`, `--max-warnings`) and `--fail-on-truncated` did not trigger. |
| `1` | Policy gate failed (threshold exceeded, or `--fail-on-truncated` triggered on `diff/line-truncated`). |
| `2` | Operational error (invalid config/flags, unreadable diff, or unknown rule ID), or agent-specific block contract (`--hook-target claude-code` / `codex` / `gemini` / `cursor` — see [`docs/HOOKS.md`](HOOKS.md)). |

Key enterprise-facing flags treated as stable interfaces:
- `--no-evidence`: Redacts `evidence` to `"[redacted]"` and replaces `message` with the rule's static `short_description` (or a generic placeholder for custom rules) across all output formats while preserving `rule_id`, `severity`, `language`, `file`, `line`, summary counts, and `schemas/report.schema.json` conformance.
- `--fail-on-truncated`: Fails closed (exit `1`, receipt `"verdict": "fail"`) when any `diff/line-truncated` finding is present, even under `--fail-on error` or `--fail-on never`.

## 3. Rule-ID Stability & Deprecation Policy

- **Identifiers are append-only:** Existing rule IDs (e.g., `rust/added-ignore`, `ci/workflow-weakened`, `diff/policy-weakened`) are not silently renamed or repurposed.
- **Deprecation window:** Deprecated rule IDs remain documented in `CHANGELOG.md` and accepted by `testwash.toml`, `--disable-rule`, and `--enable-rule` for at least **one minor release** during `0.x` (and until the next major release after `1.0`).
- **Severity changes:** Raising or lowering a rule's default severity is noted explicitly in `CHANGELOG.md`. Repos that pin severities in `testwash.toml` keep their explicit overrides.
- **Catalog validation:** `src/rules.rs` invariants are tested on every run (`rules::tests::rule_registry_invariants_hold`).

## 4. Machine-Readable Outputs

- **JSON report (`--format json`):** Conforms to [`schemas/report.schema.json`](../schemas/report.schema.json).
- **Verification receipt (`--receipt`):** Conforms to [`schemas/receipt.schema.json`](../schemas/receipt.schema.json); deterministic and timestamp-free. Breaking changes require bumping `schema_version` (`RECEIPT_SCHEMA_VERSION`).
- **SARIF (`--format sarif`):** Conforms to SARIF `v2.1.0` (`uriBaseId: %SRCROOT%`).
- **Enforcement:** Both checked-in JSON schemas are validated against real CLI output in `tests/config.rs` (`emitted_report_and_receipt_match_checked_in_schemas`).

## 5. Non-Suppressible Integrity Invariants

The following findings are never silenced by inline `testwash:allow` comments:
- `diff/policy-modified`
- `diff/policy-weakened`
- `diff/line-truncated`
- `diff/hidden-unicode`

All core scanning remains offline, deterministic, and free of LLM/network calls.

## 6. Supply-Chain & Verification Gates

- All GitHub Actions references are pinned to full 40-character commit SHAs; container base images in `Dockerfile` and `.clusterfuzzlite/Dockerfile` are pinned to `@sha256:` digests.
- Dependencies, licenses, bans, and sources are enforced in CI via `cargo-deny` (`deny.toml`).
- Release artifacts include CycloneDX (`testwash.cdx.json`) and SPDX (`testwash.spdx.json`) SBOMs, `SHA256SUMS.txt`, and an attached provenance bundle (`multiple.intoto.jsonl`).
- Diff parsing is continuously fuzzed via ClusterFuzzLite (`.github/workflows/cflite.yml`).
- For regulatory mapping, integrity-only crypto export clarity, air-gapped builds, and GitHub-independent verification, see [`docs/COMPLIANCE.md`](COMPLIANCE.md).
- For direct library, subprocess, MCP, and agent-hook embedding patterns, see [`docs/EMBEDDING.md`](EMBEDDING.md).
