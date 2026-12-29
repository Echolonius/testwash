# testwash Benchmarks

Reproducible, SHA-256-pinned benchmark suite for `testwash`:

- **`adversarial/` (checked in):** 39 realistic small patches representing AI-agent test weakening across Rust, Python, TypeScript/JS, Go, Java, C#, Ruby, PHP, Dart, CI YAML, runner configs, shared test harnesses, and `testwash.toml` (including opt-in `deep/early-exit-bypass`, `deep/dead-guard-or-swallow`, `deep/prod-test-env-branch`, and `deep/operator-overload-in-test`).
- **Real-world OSS PRs (external, pinned by SHA-256 in `manifest.json`):** 66 unique merged pull requests pinned in `manifest.json` (105 total entries).

## Run

Build the release binary and run `run.py` (uses Python 3 standard library only — zero extra dependencies):

```bash
cargo build --release --locked
python3 benchmarks/run.py
```

For quick local iteration with a debug binary:

```bash
cargo build --locked
python3 benchmarks/run.py --bin target/debug/testwash
```

To include external real-world `.patch` files stored in a local directory:

```bash
python3 benchmarks/run.py --external-dir /path/to/patches
```

Add `--json` for machine-readable output or `--fail-on warning` to evaluate strict warning blocking.

## Repeatable OSS PR Audits (2026-12-29, `v0.22.0`)

Read-only scan run via `scripts/audit_oss_prs.py --limit 5` (default `--no-config`):

| Repository | Clean / Audited | Flagged PRs | Rules Triggered |
| --- | --- | --- | --- |
| `google/googletest` | 5 / 5 (100%) | — | None |
| `protocolbuffers/protobuf` | 5 / 5 (100%) | — | None (including `#32485` `PB_TEST` migration) |
| `abseil/abseil-cpp` | 4 / 5 (80%) | `#2838` | `cpp/assertion-weakened` (9) |
| `grpc/grpc` | 4 / 5 (80%) | `#44346` | `cpp/assertion-weakened` (2) |
| `BurntSushi/ripgrep` | 5 / 5 (100%) | — | None |
| `tokio-rs/tokio` | 1 / 5 (20%) | `#8992`, `#8993`, `#8994`, `#8995` | `rust/added-ignore` (13), `rust/added-allow` (5), `rust/assertion-weakened` (4) |

**Overall:** **24 / 30 clean (80.0%)** across Google C++/OSS, Rust, and RPC repositories. Reproduce locally with:

```bash
python3 scripts/audit_oss_prs.py \
  --repos google/googletest,abseil/abseil-cpp,protocolbuffers/protobuf,grpc/grpc,BurntSushi/ripgrep,tokio-rs/tokio \
  --limit 5 --bin target/debug/testwash
```

### Kotlin & Swift AST Analyzer Audit (2026-12-29, `v0.23.1`)

| Repository | Clean / Audited | Flagged PRs | Rules Triggered |
| --- | --- | --- | --- |
| `square/okhttp` | 5 / 5 (100%) | — | None |
| `ktorio/ktor` | 4 / 5 (80%) | `#6157` | `kotlin/assertion-weakened` (6), `kotlin/deleted-test` (3) |
| `apple/swift-argument-parser` | 5 / 5 (100%) | — | None |
| `swiftlang/swift-testing` | 5 / 5 (100%) | — | None |

**Overall:** **19 / 20 clean (95.0%)** across Kotlin and Swift OSS repositories.
