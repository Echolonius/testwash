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
