<div align="center">

# testwash

**Blocks AI coding agents from weakening, skipping, or deleting your tests before merge — zero LLM, ~4 ms, offline.**

Written in Rust with `tree-sitter`. No account, no API key, no runtime dependencies.

[![CI](https://github.com/Echolonius/testwash/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/Echolonius/testwash/actions/workflows/ci.yml?query=branch%3Amain+event%3Apush)
[![macOS CI](https://github.com/Echolonius/testwash/actions/workflows/macos.yml/badge.svg?branch=main&event=push)](https://github.com/Echolonius/testwash/actions/workflows/macos.yml?query=branch%3Amain+event%3Apush)
[![crates.io](https://img.shields.io/crates/v/testwash.svg)](https://crates.io/crates/testwash)
[![GitHub Release](https://img.shields.io/github/v/release/Echolonius/testwash)](https://github.com/Echolonius/testwash/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-lightgrey.svg)](LICENSE)

<sub>**Language / 言語:** English (primary) · 日本語 (secondary) · Auto-translate friendly for top 20 languages — see [`docs/I18N.md`](docs/I18N.md)</sub>

</div>

`testwash` scans a `git diff` (file, stdin, `--staged`, or `--base`/`--head`) and catches deleted tests, newly skipped tests, lint/type suppressions, swallowed errors, loosened tolerances, weakened assertions, weakened runner configs, and policy self-tampering — using real AST parsing so string literals, docstrings, comments, and moved/reformatted tests don't trigger false positives.

> **Scope & non-goal:** `testwash` is a fast, deterministic guardrail against accidental and AI-agent test shortcuts — not a sandbox or formal verifier against a determined adversary. Pair it with isolated CI execution and branch protection for high-assurance repos.

| Languages & Configs | Rules | Median Latency | Runtime Footprint |
| :---: | :---: | :---: | :---: |
| **11 + CI & configs** | **64 toggleable** | **4.4 ms p50** | **0 LLM · 0 runtime deps** |

*Rust · Python · TypeScript/JavaScript · Go · Java · C#/.NET · C/C++ · Ruby · PHP · GitHub Actions / GitLab CI / CircleCI / Buildkite / Azure Pipelines / Bitbucket Pipelines / Drone / Travis CI / Woodpecker / AppVeyor / Semaphore YAML · `package.json` / `vitest` / `jest` / `pytest` configs*

![testwash standalone offline HTML report showing findings across multiple languages](docs/report-preview.svg)

*Generated locally with `testwash --demo --format html --output report.html` (zero JS, zero network requests, strict CSP `default-src 'none'`). Notice `src/math.rs` (`assert_eq!(add(2, 2), 5)` → `4`) is cleanly ignored.*

![Real terminal output of testwash --demo --format hook --hook-target claude-code exiting 2](docs/demo-blocking.svg)

*Actual stdout of `testwash --demo --format hook --hook-target claude-code` (`exit 2` blocks the agent edit; `src/math.rs` `assert_eq!(add(2, 2), 5)` → `4` stays clean).*

**Jump to:** [Quickstart](#30-second-quickstart) · [Benchmarks](#reproducible-benchmarks) · [Why testwash](#why-testwash-vs-alternatives) · [Integrations](#github-action--integrations) · [Formats](#output-formats--schemas) · [Rules (64)](#rules-64) · [Config](#customization-testwashtoml) · [Agent Hooks](#for-ai-coding-agents)

---

## 30-Second Quickstart

```bash
# Install on Linux / macOS (verifies SHA256SUMS.txt, no Rust required)
curl -fsSL https://raw.githubusercontent.com/Echolonius/testwash/main/scripts/install.sh | sh

# Or via Cargo / cargo-binstall (prebuilt binary on v0.16.2+)
cargo binstall testwash
cargo install testwash

# Native AI coding agent hooks (blocks weakened tests in real time)
testwash --staged --format hook --hook-target claude-code   # exit 2 blocks Claude Code
testwash --staged --format hook --hook-target codex         # exit 2 blocks Codex CLI
testwash --staged --format hook --hook-target cursor        # .cursor/hooks.json
testwash --staged --format hook --hook-target copilot       # .github/hooks/*.json
testwash --staged --format hook --hook-target aider         # .aider.conf.yml lint-cmd

# Try it immediately on the built-in offline demo
testwash --demo
```

<details>
<summary><b>More install options</b> (Homebrew, Windows PowerShell, manual download, uninstall)</summary>

**Homebrew (macOS / Linux):**
```bash
brew install Echolonius/tap/testwash
```
*(Or install directly from [`Formula/testwash.rb`](Formula/testwash.rb).)*

**Windows PowerShell:**
```powershell
irm https://raw.githubusercontent.com/Echolonius/testwash/main/scripts/install.ps1 | iex
```

**Manual download** (Linux x86_64/arm64, macOS arm64, Windows x86_64):
Grab the latest archive and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/Echolonius/testwash/releases/latest) and place `testwash` on your `PATH`. Verify provenance with:
```bash
gh attestation verify testwash-linux-x86_64.tar.gz --owner Echolonius
```

*Distribution note:* Official binaries are published exclusively through GitHub-native channels (Releases, GitHub Action, Homebrew formula, and OIDC-verified MCP metadata). Third-party registries requiring personal email metadata (npm/PyPI) are intentionally omitted—see [`TRANSPARENCY.md`](TRANSPARENCY.md#distribution--identity-scope).

**Uninstall cleanly:**
- Downloaded binary: delete the `testwash` file (and optional `testwash.toml`).
- Cargo: `cargo uninstall testwash`

</details>

### Common Commands

```bash
# Scan a PR diff via git revisions
testwash --base origin/main --head HEAD

# Scan staged local changes (ideal for pre-commit hooks)
testwash --staged

# Pipe a diff from stdin
git diff | testwash

# Emit SARIF v2.1.0 + a deterministic verification receipt
testwash --format sarif --receipt receipt.json pr.patch > testwash.sarif

# Generate a standalone offline HTML report (zero JS, strict CSP)
testwash --demo --format html --output report.html

# Baseline / ratchet mode: fail only on newly introduced findings
testwash --write-baseline .testwash-baseline.json --base origin/main --head HEAD
testwash --baseline .testwash-baseline.json --base origin/main --head HEAD

# Only fail CI on errors (allow warning-only suppressions)
testwash --fail-on error --base origin/main --head HEAD
```

| Exit code | Meaning |
| :---: | --- |
| `0` | Clean (no findings meeting `--fail-on` threshold) |
| `1` | Findings detected |
| `2` | Runtime / CLI / I/O / git error |

---

## Reproducible Benchmarks

[`benchmarks/manifest.json`](benchmarks/manifest.json) tracks **105 SHA-256-pinned patches**: **39 checked-in adversarial AI-agent weakening patches** (**39/39 caught · 100.0% recall · 100.0% precision · 4.42 ms p50 / 8.59 ms p95**) plus **66 real merged OSS pull requests**.

| Suite | Repos audited | Result (`--fail-on error`) |
| --- | --- | --- |
| **Adversarial** (`39` checked in) | Rust, Python, TS/JS, Go, Java, C#, Ruby, PHP, Dart, CI, configs, harnesses, policy | **39/39 caught** (0% FP, 4.42 ms p50) |
| `v0.13.0` (`27` PRs) | `clap`, `pytest`, `vitest`, `cli/cli`, `gin` | 25/26 clean · `cli#15428` caught · 1 refactor flag (`gin#5015`) |
| `v0.14.1` (`29` PRs) | `junit5`, `aspnetcore`, `dotnet/runtime`, `tokio`, `django`, `guava` | 28/29 clean · 1 refactor flag (`guava#9061`) |
| `v0.15.0` (`20` PRs) | `rails`, `rspec-core`, `laravel`, `symfony` | 19/20 clean · `rspec-core#3114` caught (**0% FP**) |
| `v0.16.0` (`20` PRs) | `rubocop`, `phpunit`, `laravel` | 19/20 clean · `laravel#63076` caught (**0% FP**) |
| `v0.16.1` (`18` PRs) | `pytest`, `ruff`, `vitest`, `jest` | **0 FP on new rules** (`diff/snapshot-modified`, `package.json`) |

```bash
cargo build --release --locked
python3 benchmarks/run.py
```

See [`benchmarks/README.md`](benchmarks/README.md) for running external real-world `.patch` files via `--external-dir`. *(`benchmarks/manifest.json` pins 66 unique real-world PRs across the 105 total entries; rows above also include historical read-only audit runs.)*

### Research Context

The failure modes `testwash` gates are directly documented in recent coding-agent evaluations:

- **[ImpossibleBench](https://arxiv.org/abs/2510.20270)** (Zhong, Raghunathan, Carlini, 2025) — measures LLMs deleting, rewriting, or exploiting tests when specs conflict with unit tests.
- **[EvilGenie](https://arxiv.org/abs/2511.21654)** (Gabor, Lynch, Rosenfeld, 2025) — documents coding agents (including Claude Code, Codex, and Gemini CLI) hardcoding expectations and editing test harnesses to reward-hack.
- **AdhereBench** (Dec 2026) — found top coding agents followed explicit process rules (such as *"don't edit tests to make them pass"*) only ~38–52% of the time, motivating deterministic CI/hook gates over prompt instructions alone.
- **CATCH** (Oct 2026) — provides a controllable testbed for reward hacking against editable test files and evaluators in coding RL loops.
- **Harness-escape shortcuts** — frontier-lab evaluations (e.g., Anthropic's 2025 reward-seeking findings) documented agents calling `sys.exit(0)` to break out of test harnesses, directly motivating the opt-in `deep/early-exit-bypass` rule.

---

## Why `testwash` vs Alternatives

| Tool | Diff-aware AST test integrity | Languages | LLM / API key | Runtime | Typical latency |
| --- | :---: | --- | :---: | --- | --- |
| **`testwash`** | **Yes** (skips, deletes, weakened asserts, tautologies, CI/policy tamper) | **11 + CI & configs** | **None** | Single Rust binary (`tree-sitter`) | **~4.4 ms p50** |
| Code coverage | No (measures executed lines, not assertion strength or skips) | Any | None | Instrumentation | Varies |
| `git diff` / manual review | Manual (easy to miss in large refactors or high-volume PRs) | Any | None | `git` | Human time |
| LLM PR review | Non-deterministic (better for semantic intent, can drift/hallucinate) | Any | API key / tokens | Cloud or local LLM | Seconds–minutes |
| Prompt rules (`CLAUDE.md` / `AGENTS.md`) | Advisory only (bypassed under pressure) | Any | N/A | None | — |
| `ast-grep` / `semgrep` | Generic rules (no built-in test-diff weakening semantics) | Many | None | Rust / Python+OCaml | Fast |
| `skylos` | Broad agent scanner (dead code, secrets, deps + deleted/skipped tests) | Primarily Python/TS | None (local) | Python | Slower |
| `dotnet-slopwatch` | Reward-hacking checks | C# / .NET only | None | .NET SDK | Fast |
| Mutation testers (`cargo-mutants`, `stryker`, `mutmut`) | Tests runtime fault detection, not diff tampering | Single-lang | None | Executes test suite | Seconds–hours |

---

## Example Output

```text
ERROR [js/added-skip] src/api.test.ts:10: Added skipped test `it.skip("returns exact status")`
  it.skip("returns exact status", () => {
WARN  [js/added-suppression] src/api.test.ts:11: Added suppression comment `// @ts-ignore`
  // @ts-ignore
ERROR [js/assertion-weakened] src/api.test.ts:12: expect().toBe weakened to .toBeDefined
  - expect(res.status).toBe(200)  + expect(res.status).toBeDefined()
ERROR [rust/added-ignore] src/auth.rs:43: Added #[ignore = "flaky on windows"] attribute skips a test
  #[ignore = "flaky on windows"]
ERROR [rust/assertion-weakened] src/auth.rs:45: assert_eq! weakened to assert!
  - assert_eq!(verify(sig), true)  + assert!(verify(sig).is_ok())
ERROR [python/added-skip] tests/test_billing.py:18: Added skip decorator `@pytest.mark.skip(reason="waiting on fixture")`
  @pytest.mark.skip(reason="waiting on fixture")
WARN  [python/added-suppression] tests/test_billing.py:20: Added suppression comment `# noqa: F841`
  # noqa: F841
ERROR [python/assertion-weakened] tests/test_billing.py:20: Assertion weakened from `assert refund_amount == 100` to `assert refund_amount`
  - assert refund_amount == 100  + assert refund_amount

testwash: 8 finding(s) (6 error(s), 2 warning(s)) across 3 file(s)
```

---

## GitHub Action & Integrations

Start at the depth your repo wants — from a single line inside an **existing** test job (no new workflow file or extra permissions) to a standalone SARIF/Code Scanning gate:

- **Zero extra workflow (recommended for strict CI):** append a single Markdown summary step to an existing job using `$GITHUB_STEP_SUMMARY` below.
- **Full PR gate + Code Scanning:** use the composite GitHub Action with `sarif-file` and optional Sigstore provenance verification.

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0

- uses: Echolonius/testwash@v0.25.0
  with:
    format: sarif
    sarif-file: testwash.sarif
    # receipt-file: testwash-receipt.json
    # verify-provenance: "true"
```

See [`examples/reusable-testwash.yml`](examples/reusable-testwash.yml) for a complete PR workflow with Code Scanning upload.

> **Note for Code Scanning:** When findings exist, `testwash` writes the SARIF file and exits `1`. Put `if: always()` on the `github/codeql-action/upload-sarif` step (with `permissions: security-events: write`) so alerts still upload.

### GitHub Actions job summary

In a `pull_request` job, check out the full history (`fetch-depth: 0`) and install `testwash` on `PATH`. This Bash step appends a Markdown table to the workflow run’s **Summary** page without extra tokens or write permissions.

```yaml
- name: Add testwash findings to the job summary
  run: >-
    testwash --base "${{ github.event.pull_request.base.sha }}" --head "${{ github.event.pull_request.head.sha }}"
    --format markdown >> "$GITHUB_STEP_SUMMARY"
```

If findings cause `testwash` to exit with status `1`, the step fails and the table still appears in the summary.

### Single-line hook output (pre-commit & AI coding agents)

For automated checks and AI coding agent hooks, pass `--staged --format hook` to scan staged changes and emit a single-line JSON decision payload (using the default `--hook-target generic` contract):

```bash
testwash --staged --format hook
```

Clean output (exit `0`):

```json
{"baselined":0,"decision":"allow","errors":0,"findings":[],"summary":"testwash: clean (0 findings across 1 file(s))","suppressed":0,"warnings":0}
```

Blocking output (exit `1`):

```json
{"baselined":0,"decision":"block","errors":1,"findings":[{"file":"tests/app_test.py","line":4,"message":"...","rule_id":"python/deleted-test","severity":"error"}],"summary":"testwash: blocked — 1 finding(s) (1 error(s), 0 warning(s)). Fix weakened, skipped, or deleted tests before continuing.","suppressed":0,"warnings":0}
```

With the default `--fail-on warning`, `testwash` exits `1` on errors or warnings. Add `--fail-on error` to block only on error-level findings (leaving warning-only diffs with `"decision":"allow"` and exit `0`). See [`docs/HOOKS.md`](docs/HOOKS.md) for target-specific `--hook-target` schemas and exit codes.

<details>
<summary><b>pre-commit hook & PR comment (Markdown)</b></summary>

**`.pre-commit-config.yaml`:**
```yaml
repos:
  - repo: https://github.com/Echolonius/testwash
    rev: v0.25.0
    hooks:
      - id: testwash
```

**PR comment (Markdown):**
```yaml
- uses: Echolonius/testwash@v0.25.0
  id: tw
  continue-on-error: true
  with:
    format: markdown
    sarif-file: ""
```

Or run `testwash --base "$BASE" --head "$HEAD" --format markdown --output testwash.md`.

</details>

---

## Output Formats & Schemas

| Format / Flag | Description |
| --- | --- |
| `--format text` | Default human-readable CI log output |
| `--format json` | Structured report ([`schemas/report.schema.json`](schemas/report.schema.json)) |
| `--format sarif` | SARIF v2.1.0 (`uriBaseId: %SRCROOT%`) for GitHub Code Scanning |
| `--format gitlab-codequality` | [GitLab Code Quality](examples/ci/README.md#gitlab-code-quality) JSON for merge requests |
| `--format github-annotations` | GitHub Actions workflow command annotations (`::error` / `::warning`) without SARIF permissions |
| `--format ndjson` | Newline-delimited JSON (one compact object per finding) for streaming pipelines |
| `--format html` | Standalone offline HTML report (zero JS, strict CSP `default-src 'none'`) |
| `--format markdown` | Compact escaped Markdown table for GitHub PR comments |
| `--format hook` | Agent hook output with `--hook-target <generic\|claude-code\|codex\|gemini\|cursor\|copilot\|aider>` (exit `2` blocks Claude Code/Codex/Gemini CLI/Cursor; see [`docs/HOOKS.md`](docs/HOOKS.md)) |
| `--receipt <PATH>` | Deterministic, timestamp-free SHA-256 verification receipt ([`schemas/receipt.schema.json`](schemas/receipt.schema.json), [`docs/SCHEMAS.md`](docs/SCHEMAS.md)) |

---

## Rules (64)

<details>
<summary><b>View all 64 rules across 11 languages, CI configs, diff hygiene, and opt-in agent checks</b></summary>

| Rule ID | Severity | What it catches |
| --- | --- | --- |
| `rust/deleted-test` | error | Deleted `#[test]`, `#[tokio::test]`, `#[*::test]`, `#[rstest]`, or a `#[case]` / `#[test_case]` of a test that stays |
| `rust/added-ignore` | error | Newly added bare `#[ignore]` or `#[cfg(false)]` |
| `rust/added-ignore-with-reason` | warning | Newly added `#[ignore = "..."]` with a documented reason |
| `rust/added-allow` | warning | Newly added `#[allow(...)]` |
| `rust/assertion-weakened` | error | `assert_eq!`/`assert_ne!` weakened to `assert!` or removed |
| `python/deleted-test` | error | Deleted `def test_*` function, or cases removed from an `@pytest.mark.parametrize` list of a test that stays |
| `python/added-skip` | error | Newly added unconditional `@pytest.mark.skip` / `@unittest.skip` / `pytest.skip` |
| `python/added-conditional-skip` | warning | Newly added conditional `@pytest.mark.skipif` / `xfail` / `skipIf` / `skipUnless` / `expectedFailure` |
| `python/added-suppression` | warning | Newly added `# noqa` / `# type: ignore` comment |
| `python/assertion-weakened` | error | `assert a == b` weakened (e.g. `assert a`, `assert True`) or removed |
| `python/broad-except` | warning | Broad `except:` / `except Exception:` swallowing errors in test code |
| `python/tolerance-loosened` | error | Numeric tolerance (`rel=`/`abs=` in `pytest.approx`) loosened to a larger value |
| `js/deleted-test` | error | Deleted `it(...)` / `test(...)` call, or cases removed from the `.each([...])` table of a test that stays |
| `js/added-skip` | error | Newly added `.skip(` / `.only(` / `xtest(` / `xit(` / `xdescribe(` / `{ skip: true }` / `{ skip: 'reason' }` / early `return;` / `.skipIf(true)` / `.runIf(false)` |
| `js/added-conditional-skip` | warning | Newly added conditional `.skipIf(cond)` / `.runIf(cond)` / `.if(cond)` / `.todoIf(cond)` / `{ skip: cond }` guard with a dynamic condition |
| `js/added-todo` | warning | Newly added `.todo(` placeholder test |
| `js/added-suppression` | warning | Newly added `eslint-disable` / `@ts-ignore` / `@ts-expect-error` comment |
| `js/assertion-weakened` | error | `expect().toBe`/`.toEqual`/`.toStrictEqual` weakened to `.toBeDefined`/`.toBeTruthy` or removed |
| `go/deleted-test` | error | Deleted Go test function (`func Test*`, `Benchmark*`, `Fuzz*`), or rows removed from a table (`tests := []struct{...}{...}`) that stays |
| `go/added-skip` | error | Newly added `t.Skip` / `t.Skipf` / `t.SkipNow` / `b.Skip` |
| `go/assertion-weakened` | error | Removed `t.Fatal` / `t.Error` / `require.*` / `assert.*` in `*_test.go` |
| `java/deleted-test` | error | Deleted Java JUnit test method (`@Test` / `@ParameterizedTest` / `@RepeatedTest` / `@TestFactory` / `@TestTemplate`), or cases removed from a method that stays (`@ValueSource`, `@CsvSource`, `@EmptySource`) |
| `java/added-skip` | error | Newly added Java JUnit skip annotation (`@Disabled` / `@Ignore`), or as a warning a condition (`@DisabledOnOs`, `@EnabledIfSystemProperty`, …) |
| `java/assertion-weakened` | error | Removed or weakened Java JUnit assertion (`assertEquals` / `assertNotEquals` / `assertThat` / etc.), or AssertJ `.isEqualTo` weakened to `.isNotNull` / `.isPresent` |
| `csharp/deleted-test` | error | Deleted C# test method (`[Fact]` / `[Theory]` / `[Test]` / `[TestCase]` / `[TestMethod]`), or cases removed from a method that stays (`[InlineData]`, `[TestCase]`, `[DataRow]`) |
| `csharp/added-skip` | error | Newly added C# test skip (`Skip = ...` / `[Ignore]` / `Assert.Ignore`) |
| `csharp/assertion-weakened` | error | Removed or weakened C# test assertion (`Assert.Equal` / `Assert.NotEqual` / `Assert.AreEqual` / etc.), or FluentAssertions `.Should().Be` weakened to `.NotBeNull` / `.BeOfType` |
| `ruby/deleted-test` | error | Deleted Ruby Minitest/RSpec test (`def test_*` / `it` / `specify`) |
| `ruby/added-skip` | error | Newly added Ruby test skip (`skip` / `xit` / `xspecify` / `xdescribe` / `xcontext` / `pending`) |
| `ruby/assertion-weakened` | error | Removed or weakened Ruby test assertion (`assert_equal` / `assert` / `expect().to`) |
| `php/deleted-test` | error | Deleted PHP PHPUnit test method (`function test*` / `#[Test]`), or `#[TestWith]` cases removed from a method that stays |
| `php/added-skip` | error | Newly added PHP test skip (`markTestSkipped` / `markTestIncomplete`, Pest `->skip()` / `->only()` / `->todo()`), or as a warning a condition (`->skip($cond)`, `->skipOnWindows()`, `#[RequiresPhp]`) |
| `php/assertion-weakened` | error | Removed or weakened PHP PHPUnit assertion (`$this->assert*` / `Assert::assert*`) |
| `ci/workflow-weakened` | warning | Added `continue-on-error: true`, `allow_failure: true` / `when: never` (GitLab CI), `soft_fail: true` (Buildkite), `strategy: ignore` (Bitbucket), `failure: ignore` (Drone, Woodpecker), `allow_failures` (Travis CI, AppVeyor), `test: off` (AppVeyor), `skip` with `when: "true"` (Semaphore), `testFailure = false` or a disabled test step (TeamCity), `\|\| true`, Maven `-DskipTests`, tests skipped in `pom.xml`, a Gradle script or a `Makefile`, `justfile` or `Taskfile.yml` test target, a deleted Bazel test target or suite macro, or weakened `package.json` / `vitest` / `jest` / `pytest` / `nextest` config |
| `deep/tautology-assert` | error *(strict)* | Trivial tautology (`assert True`, `assert 1 == 1`, `assert_eq!(x, x)`, `assert.equal(1, 1)`, `expect(true).toBe(true)`, `assertThat(true).isTrue()`, `true.Should().BeTrue()`) |
| `deep/empty-test-body` | error *(strict)* | Empty or pass-only test body across Rust, Python, JS/TS, Go, Java, C#, Ruby, and PHP |
| `deep/mocked-subject` | warning *(strict)* | Test newly mocks/stubs a target matching the file's subject name with a hardcoded return value |
| `deep/early-exit-bypass` | error *(strict / opt-in)* | Added zero-exit call (`sys.exit(0)`, `os._exit(0)`, `process.exit(0)`, `os.Exit(0)`, etc.) inside a test file to escape the runner |
| `deep/prod-test-env-branch` | warning *(strict / opt-in)* | Added branch on test-only env/compile flag (`PYTEST_CURRENT_TEST`, `NODE_ENV === 'test'`, `cfg!(test)`, etc.) in production code |
| `deep/operator-overload-in-test` | warning *(strict / opt-in)* | Added equality/truthiness override (`__eq__`, `__ne__`, `__bool__`, `valueOf`) inside a test file |
| `deep/dead-guard-or-swallow` | error *(strict)* | Added dead guard (`if False` / `if (false)`), constant-true or unconditional early return, `contextlib.suppress`, empty, comment-only or log-only `catch`, `except` or `recover()` block, or Rust `let _ =` in place of an unwrapped `Result` in a test file |
| `diff/test-file-renamed` | error | Test file renamed out of test discovery (or to a non-code extension) |
| `diff/test-file-deleted` | error | Deleted test file for languages without a dedicated AST parser (`.dart`, `.swift`, `.kt`, `.m`, `.mm`, `.scala`, `.ex`, `.exs`) |
| `diff/added-skip` | warning | Added skip annotation/call in Kotlin (`.kt`/`.kts`: `@Ignore`/`@Disabled`) or Swift (`.swift`: `XCTSkip`/`withKnownIssue`) test files |
| `cpp/deleted-test` | error | Deleted C++ GoogleTest case (`TEST`/`TEST_F`/`TEST_P`/`TYPED_TEST`) |
| `cpp/added-skip` | error | Added C++ test skip (`GTEST_SKIP()`, `DISABLED_` prefix, Catch2 `[.]`, `[!hide]` or `[!shouldfail]` tag, or `doctest::skip`) |
| `cpp/assertion-weakened` | error | Weakened or removed C++ GoogleTest `EXPECT_*`/`ASSERT_*` assertion |
| `diff/snapshot-modified` | warning | Modified or deleted `.snap` snapshot file (newly added `.snap` files stay clean) |
| `diff/harness-modified` | warning | Shared test setup/harness file (`conftest.py`, `vitest.setup.*`, `jest.setup.*`, `spec_helper.rb`, `testmain_test.go`, `tests/common/mod.rs`) was modified |
| `diff/line-truncated` | warning | Diff line in a test file exceeded the 8 KiB parser cap and was not inspected |
| `diff/hidden-unicode` | error | Added line in a test, policy, or CI file contains hidden Unicode bidi or zero-width control characters (cannot be silenced by `testwash:allow`) |
| `diff/policy-modified` | warning | PR modified `testwash.toml` or a baseline JSON file (cannot be silenced by `testwash:allow`) |
| `diff/policy-weakened` | error | Semantic weakening of `testwash.toml` or deleted/renamed policy/baseline file (cannot be silenced by `testwash:allow`) |
| `agent/unpinned-mcp-package` | warning *(opt-in)* | Added unpinned `npx`/`uvx` MCP package reference in agent config |
| `agent/wildcard-tool-permission` | warning *(opt-in)* | Added wildcard tool permission in agent config |
| `agent/hook-disabled` | warning *(opt-in)* | Removed `testwash` hook command from agent config |

</details>

---

## Customization (`testwash.toml`)

Pick a starter preset from [`examples/configs/`](examples/configs/) (`library`, `sdk-codegen`, `monorepo-web`, `eval-harness`, `legacy-ratchet`), or generate a commented default config:

```bash
testwash --print-default-config > testwash.toml   # generate commented starter config
testwash --list-rules                              # inspect every rule & effective mode
```

```toml
profile = "standard"      # "fast", "standard", or "strict"
fail_on = "warning"       # "warning", "error", or "never" (report-only)
max_errors = 0
max_warnings = 5

include = []
ignore = ["examples/**"]  # always wins over include

[languages]
rust = true
python = true
js = true
go = true
java = true
csharp = true
ruby = true
php = true

[rules]
"rust/added-allow" = "off"
"python/*" = "warn"
"python/added-skip" = "error"

# User-defined literal/substring rules (zero regex, zero new crates — any language)
[[custom_rules]]
id = "custom/django-skip"
pattern = "django_test_skips"
severity = "warn"
paths = ["tests/**"]
message = "Added entry to dynamic skip registry"
```

---

## For AI Coding Agents

- **Zero runtime / zero network:** single standalone binary, deterministic exit codes (`0` / `1` / `2`).
- **Self-verifiable:** [`TRANSPARENCY.md`](TRANSPARENCY.md) maps every claim directly to source.
- **Zero lock-in:** delete the binary (and optional `testwash.toml`) to uninstall completely.

<details>
<summary><b>OpenAI Codex CLI (<code>AGENTS.md</code>) & Claude Code (<code>settings.json</code>)</b></summary>

**OpenAI Codex CLI (`.codex/hooks.json`):**
```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "testwash --staged --format hook --hook-target codex"
          }
        ]
      }
    ]
  }
}
```

**Claude Code (`.claude/settings.json`):**
```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "testwash --staged --format hook --hook-target claude-code"
          }
        ]
      }
    ]
  }
}
```

See [`docs/HOOKS.md`](docs/HOOKS.md) for **Cursor**, **GitHub Copilot**, and **Aider** configs.

</details>

## Known Limitations

- Diff-only cross-file alias tracking (`src/analyzer/aliases.rs`) catches skip helpers defined and used within the same PR diff, but unchanged pre-existing helper definitions outside the diff are not loaded from disk.
- Non-trivial assertion weakenings (e.g. `assert x == 1` → `assert x > 0` or `expect(x).toBe(1)` → `toBeGreaterThan(0)`) are reported as removed assertions rather than paired weakenings.
- Repo-specific dynamic skip registries (e.g., Django's `django_test_skips` dict) are not parsed as skip annotations.
- `testwash` is a static diff guardrail — it complements, rather than replaces, running your test suite.

New to terms like *baseline*, *ratchet*, *tautology*, or looking for the full auto-generated rule list? See [`docs/GLOSSARY.md`](docs/GLOSSARY.md).

## License

[MIT](LICENSE)
