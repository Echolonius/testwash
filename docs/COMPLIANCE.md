# Compliance, Export, and Sovereign Deployment Overview

This document gives procurement, security, and regulatory reviewers a factual engineering summary of `testwash`'s posture. It is **not legal advice**; organizations should validate applicability against their own jurisdiction and counsel.

## 1. Regulatory & Framework Mapping

| Framework / Standard | Relevant Expectation | How `testwash` Supports It |
| --- | --- | --- |
| **EU Cyber Resilience Act (CRA)** | SBOM availability, vulnerability handling, secure defaults, minimal attack surface | Release bundles attach CycloneDX (`testwash.cdx.json`) and SPDX (`testwash.spdx.json`) SBOMs; vulnerability reporting lives in [`SECURITY.md`](../SECURITY.md); zero network/LLM dependencies in core analysis; non-suppressible policy/integrity rules (`diff/policy-modified`, `diff/policy-weakened`, `diff/line-truncated`, `diff/hidden-unicode`). |
| **US Executive Order 14028** | Machine-readable SBOMs, build provenance, reproducible locked builds | `Cargo.lock` locked builds (`--locked`), release provenance bundle (`multiple.intoto.jsonl`), SHA-256 checksums (`SHA256SUMS.txt`), and dependency/license gating via `cargo-deny` (`deny.toml`). |
| **CISA Secure-by-Design** | Memory safety, pinned supply chain, fail-closed options | Written in Rust; all GitHub Actions pinned to full 40-char commit SHAs and container bases pinned to `@sha256:` digests; continuous parser fuzzing via ClusterFuzzLite (`.github/workflows/cflite.yml`); opt-in fail-closed controls (`--fail-on-truncated`, `--policy-base`). |

## 2. Integrity-Only Cryptography & Export Clarity

- `testwash` implements **SHA-256 hashing solely for content integrity and deterministic receipts** (e.g., `diff_sha256`, `config_sha256`, `policy_base_sha256`, `binary_sha256`, and baseline/benchmark checksums).
- `testwash` does **not** implement confidentiality encryption, symmetric/asymmetric ciphers, key exchange, TLS, VPNs, or certificate management.
- No cryptographic hardware or external crypto runtime crates are used in the default core CLI binary.

## 3. Zero-Telemetry, Zero-PII & Data Minimization

- **Zero outbound traffic:** The core binary has no telemetry, analytics, crash reporting, update checks, or LLM API calls. `scripts/check_sync.py` asserts `Cargo.toml` `[dependencies]` contains no network/async crates.
- **Data minimization for regulated diffs:** Pass `--no-evidence` to redact `evidence` to `"[redacted]"` and replace finding `message` strings with static rule descriptions across all output formats (`text`, `json`, `sarif`, `markdown`, `html`, `hook`) after analysis and receipt hashing complete.

## 4. Air-Gapped & Sovereign Offline Builds

`testwash` builds and runs completely offline once crate sources are mirrored:

```sh
# On a connected staging host (one time per release/Cargo.lock)
cargo vendor vendor/

# On the air-gapped build host
cargo build --locked --offline --release
```

Configure `.cargo/config.toml` on the air-gapped host to point `crates-io` at the vendored directory as documented in Cargo's offline vendoring guide. Runtime execution requires no internet access and reads only the diff input (stdin or file) and optional local policy/baseline files.

## 5. GitHub-Independent Verification

You do not need to trust GitHub's live UI to verify a release artifact:

1. **Checksum verification:** Verify downloaded archives against `SHA256SUMS.txt` (`sha256sum -c SHA256SUMS.txt`).
2. **Provenance verification:** Validate the attached SLSA/in-toto attestation bundle (`multiple.intoto.jsonl`) offline with your organization's trusted root / verifier.
3. **SBOM audit:** Inspect `testwash.cdx.json` (CycloneDX) and `testwash.spdx.json` (SPDX) alongside `Cargo.lock` and `deny.toml`.
4. **Source self-verification:** Run `python3 scripts/check_sync.py` locally to verify rule counts, manifest versions, and the zero-network-dependency invariant directly from source.

## 6. AI-Safety & Eval-Tampering Forensic Chain

For teams gating AI-generated pull requests or evaluation suites, combining these built-in controls provides an auditable, tamper-evident gate:

1. **`diff/hidden-unicode`** — flags Trojan Source bidirectional overrides/isolates (`U+202A`–`U+202E`, `U+2066`–`U+2069`) and invisible zero-width/directional marks (`U+200B`–`U+200F`, mid-file `U+FEFF`) in test, policy, and CI files, rendered with explicit `U+XXXX` notation and immune to inline `testwash:allow`.
2. **`--fail-on-truncated`** — fails closed (exit `1`, receipt `"verdict": "fail"`) if any test-file diff line exceeded the 8 KiB parser cap (`diff/line-truncated`), even under `--fail-on error` or `--fail-on never`.
3. **`--policy-base <PATH>`** — enforces monotonic tightening against an org-controlled base policy; any repo-level attempt to weaken profiles, thresholds, rules, languages, ignore globs, or inline-allow settings exits `2` with every violation listed.
4. **`--receipt <PATH> --receipt-bind-binary`** — emits a deterministic SHA-256 receipt binding the verdict to the exact diff, effective config, optional `policy_base_sha256`, and running binary digest (`binary_sha256`), leaving default 15-key receipts unchanged when omitted.
