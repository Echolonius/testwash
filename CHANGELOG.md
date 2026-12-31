# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **GitLab Code Quality (`--format gitlab-codequality`).** Report findings in merge requests. Fingerprints follow findings across line changes and distinguish repeated matches (#244).
- **GitHub Actions workflow command annotations (`--format github-annotations`).** Emit properly escaped `::error` / `::warning` annotations inline without requiring SARIF upload permissions (#245).
- **Streaming NDJSON output (`--format ndjson`).** Emit one compact JSON finding object per line for large monorepo pipelines (#269).
- **JS/TS promise-rejection swallowing (`deep/dead-guard-or-swallow`).** Flag empty, comment-only, `undefined`/`null`/`void 0`, and `console.*`-only `.catch()` handlers (#235).
- **Python `xfail` strictness downgrades (`python/added-skip`).** Flag `strict=True` changed to `strict=False` on `pytest.mark.xfail` and `pytest.xfail`, while keeping tightening clean (#234, #272).
- **GitHub Actions `paths-ignore` test hiding (`ci/workflow-weakened`).** Flag newly added inline arrays and list items excluding test directories/globs (#270).
- **Rust empty `Err(_)` match arms (`deep/dead-guard-or-swallow`).** Flag `Err(_) => {}` / `()` / comment-only arms swallowing failures in test files (#239).
- **Jenkinsfile scripted `try/catch` swallowing (`ci/workflow-weakened`).** Flag empty or `echo`-only `catch` blocks in test stages while keeping rethrows clean (#233).
- **Starter CI & policy examples.** Added Bitbucket Pipelines and Drone CI drop-in recipes (`examples/ci/`), plus Kotlin/Android Gradle and Swift/Xcode/SPM policy presets (`examples/configs/`) (#249, #250, #251).

### Fixed

- **XML 1.0 escaping in JUnit output (`--format junit`).** Added `escape_xml` to escape apostrophes as `&apos;` and strip disallowed C0 control characters while preserving tabs, newlines, carriage returns, and UTF-8 (#273).
- **Clean-up commands in test targets (`ci/workflow-weakened`).** A line such as `docker rm -f db || true` in a test target of a Makefile or a justfile is no longer reported. A test after a clean-up on the same line (`rm -rf out; cargo test || true`) now is, also in a Jenkinsfile, a TeamCity script and a Taskfile.
- **C# lost cases (`csharp/deleted-test`).** The message no longer shows an internal placeholder as the name of a method that stands outside the diff.

### Testing

- Added CLI receipt determinism and binary-binding checks across CRLF vs LF line endings (#248).
- Added a 550-finding HTML report stress test covering escaping, CSP, and `@media print` (#247).

## [0.25.0] - 2026-12-29

### Added

- **Swift Testing and XCTest (`src/analyzer/swift.rs`):** `swift/added-skip` now flags `@Test(.disabled(...))` and `@Suite(.disabled(...))`, and a condition such as `.enabled(if: isCI)` as a warning (#215). `swift/deleted-test` flags a test that stays with fewer cases of `@Test(arguments: [...])`, also when the hunk shows only one end of the list (#217). `deep/tautology-assert` flags `#expect(true)`, `#expect(1 == 1)`, `#require(true)`, `XCTAssertTrue(true)` and `XCTAssertEqual(1, 1)` (#216).
- **Ed25519 receipt signing & offline verification (`--sign-receipt`, `--verify-receipt`, `src/receipt.rs`):** zero-dep OpenSSH Ed25519 signing and offline verification for tamper-evident audit receipts (#303).
- **Before/after regression fixture harness (`scripts/run_fixtures.py`, `fixtures/`):** zero-dep fixture runner validating real diff regressions cleanly (#304).

### Fixed

- **Removed `#expect`, `#require` and `XCTUnwrap` (`src/analyzer/swift.rs`):** `swift/assertion-weakened` never saw a removed `#expect(...)` or `#require(...)` since the grammar reads them as macros. A check rewritten from XCTest to Swift Testing, such as `XCTAssertEqual(a, b)` to `#expect(a == b)`, and an edited expected value stay clean (#218).
- **Swift tests at the edge of a hunk (`src/analyzer/swift.rs`):** a test that only loses a line of its body, or whose `@Test` git aligns with that of a deleted neighbour, is no longer a `swift/deleted-test`. New tests cover a test that moves to another file (#218).
- **Multiline JS/TS `expect()` formatting (`src/analyzer/js.rs`):** cancels false-positive `assertion-weakened` findings on multiline `expect()` reformats with trailing commas (#307).

### Changed

- **Splash & docs sync (`README.md`, `docs/`):** aligned stale version and 64-rule counts across splash, `docs/social-preview.svg`, `docs/STATUS.md`, and `docs/llms.txt` (#308).

## [0.24.0] - 2026-12-29

### Added

- **Inequality-loosening rule (`deep/inequality-loosening`, `src/analyzer/deep.rs`):** flags exact equality assertions (`==`, `toBe`, `toEqual`, `toStrictEqual`) loosened to inequality checks (`>=`, `>`, `<=`, `<`, `toBeGreaterThan*`, `toBeLessThan*`) within the same hunk (#297).
- **Base-ref config pinning (`--config-ref <REV>`, `src/main.rs`):** loads `testwash.toml` / `.testwash.toml` from a trusted git revision instead of the PR working tree to prevent policy tampering during scans (#298).
- **One-command hook installer (`--install-hook <TARGET>`, `src/main.rs`):** idempotently merges hook config for Claude Code, Gemini, Cursor, and Codex, and prints ready-to-paste configs for Copilot and Aider (#299).
- **Opt-in hardcoded-return warning (`deep/hardcoded-return-in-prod`, `src/analyzer/deep.rs`):** flags compound literal-equality branches returning hardcoded literals in production code (#300).
- **Dynamic auto-generated glossary (`docs/GLOSSARY.md`, `scripts/gen_glossary.py`):** keeps the full rule catalog synced automatically with `src/rules.rs` via `scripts/check_sync.py` (#285).

### Changed

- **Release profile tuning (`Cargo.toml`):** enabled full LTO (`lto = true`) and `codegen-units = 1` for smaller, faster release binaries (#296).
- **Automated Homebrew tap sync & cross-session guardrails (`.github/workflows/release.yml`, `AGENTS.md`):** adds `update-homebrew-tap` job and durable continuity rules (#284).

## [0.23.2] - 2026-12-29

### Added

- **Kotlin on par with Java, and Kotest (`src/analyzer/kotlin.rs`):** `kotlin/deleted-test` now flags a deleted Kotest test (`test("...")`, `it`, `should`, `then`, `scenario`, `"..." { }`) (#211) and a test that stays with fewer cases of `@ValueSource`, `@CsvSource`, `@NullSource` or `@EmptySource` (#212). `kotlin/added-skip` flags `xtest`, `xit`, `xcontext` and their siblings, a `!` before a Kotest name and `.config(enabled = false)` (#211), and `@DisabledOnOs`, `@EnabledIf` and the other JUnit conditions as warnings (#214). `kotlin/assertion-weakened` flags a weakened AssertK, AssertJ or Truth chain, and MockK's `verify(exactly = n) { }` that becomes `verify { }` (#213).
- **Lost cases of parameterized tests in Python, JS/TS, Go and PHP (`src/analyzer/cases.rs`):** `deleted-test` now flags a test that stays with fewer cases of `@pytest.mark.parametrize` (#219), `test.each([...])` / `it.each([...])` / `describe.each([...])` (#220), a Go table such as `tests := []struct{...}{...}` (#221) or `#[TestWith(...)]` (#222), also when the hunk shows only one end of the list. An edited case, or a list that moves to a variable or a data provider, stays clean. An `.each` table on the line of `test.each(` that changes is no longer a deleted test.
- **TeamCity, AppVeyor, Semaphore, Task and just (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now scans the Kotlin DSL under `.teamcity/` (`testFailure = false`, `nonZeroExitCode = false`, and `enabled = false` in a step that tests) (#224), `appveyor.yml` (`test: off`, `allow_failures`) (#225), `.semaphore/*.yml` (`skip` with `when: "true"`, `run` with `when: "false"`) (#226), and the test recipes of a `justfile` and test tasks of a `Taskfile.yml` (a `-` prefix, `ignore_error: true`) (#227), each also for `|| true` and the other shell bypasses. `diff/hidden-unicode` covers these files too.

### Fixed

- **macOS CI & release runners (`.github/workflows/macos.yml`, `.github/workflows/release.yml`):** switched from saturated `macos-latest` arm64 and retired `macos-14` to `macos-15-intel` (still cross-compiling `aarch64-apple-darwin` release tarballs) (#280).
- **MCP & text summary tests (`tests/integration.rs`, `src/output.rs`):** added end-to-end `testwash --mcp` stdio round-trip tests for `explain_rule` and `check_diff` baseline (#278), plus unit test coverage for suppressed/baselined counts in `--format text` (#277).
- **Kotlin tests at the edge of a hunk (`src/analyzer/kotlin.rs`):** a test that only loses a line of its body, or whose `@Test` git aligns with that of a deleted neighbour, is no longer a `kotlin/deleted-test`, and a test moved to a file such as `src/commonTest/kotlin/SumTest.kt` cancels like one moved within `src/test/`.

## [0.23.1] - 2026-12-29

### Added

- **JUnit XML output (`--format junit`, `src/output.rs`, `src/main.rs`):** zero-dependency JUnit XML renderer for Jenkins, GitLab, and CircleCI test UIs with XML-escaped paths and messages (#192).
- **Compact stderr summary (`--summary-only`, `src/output.rs`, `src/main.rs`):** one-line outcome summary for large monorepo PRs with unchanged exit codes (#193).
- **CLI & receipt hardening tests (`tests/integration.rs`):** added tests for `--receipt-bind-binary` (64-char hex `binary_sha256`), empty/CRLF/BOM/missing positional diff files, and verified MCP stdio tests (#194, #195, #196).

### Fixed

- **Release workflow macOS runner (`.github/workflows/release.yml`):** switched `macos-latest` to `macos-14` to avoid 15-minute runner queue timeouts.

## [0.23.0] - 2026-12-29

### Added

- **Kotlin & Swift full AST analyzers (`src/analyzer/kotlin.rs`, `src/analyzer/swift.rs`):** added full tree-sitter AST analyzers powered by `tree-sitter-kotlin-ng v1.2.0` (#119) and `tree-sitter-swift v0.7.6` (#120), registering `kotlin/deleted-test`, `kotlin/added-skip`, `kotlin/assertion-weakened`, `swift/deleted-test`, `swift/added-skip`, and `swift/assertion-weakened` (**62 rules across 11 languages**).
- **Jenkins pipelines (`src/analyzer/ci.rs`):** the `Jenkinsfile` / `*.jenkinsfile` scan of `ci/workflow-weakened` (#147) now follows blocks, stages and strings. It also finds a `catchError(...)` or `when { expression { return false } }` that is spread over several lines and `when { branch 'never' }`, and leaves alone what weakens no test: `catchError` that still fails the build, `post` steps, cleanups such as `docker rm -f db || true`, and stages that build or deploy, unless they swallow a test command (#158).
- **Masked Catch2 and doctest cases (`src/analyzer/cpp.rs`):** `cpp/added-skip` now flags a Catch2 test case that gains a `[.]`, `[.name]`, `[!hide]` or `[!shouldfail]` tag (#182) and an added `doctest::skip()` decorator (#183). `FRIEND_TEST(...)` no longer counts as a test case, so removing one is no `cpp/deleted-test` (#184).
- **Bitbucket Pipelines, Drone, Travis CI and Woodpecker (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now scans `bitbucket-pipelines.yml` (`on-fail` with `strategy: ignore`) (#162), `.drone.yml` (`failure: ignore`) (#163), `.travis.yml` (`allow_failures`) (#164) and `.woodpecker.yml` / `.woodpecker/*.yml` (`failure: ignore`) (#165), each also for `|| true` and the other shell bypasses. `diff/hidden-unicode` covers these files too.
- **Swallowed failures in Python, Go and Rust (`src/analyzer/deep.rs`):** `deep/dead-guard-or-swallow` now flags an `except` block that only calls `print(...)` or a logger after a `try` block with an assertion (#172), a deferred `recover()` in a Go test that does nothing or only logs (#173), and `let _ = f();` where a Rust test had `f().unwrap()`, `f().expect(...)` or `f()?` (#174).
- **Build files and nextest (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now scans `nextest.toml` for added or raised `retries` and for a `default-filter` that leaves tests out (`none()`, `not ...`) (#167). It also flags a deleted `*_test_suite(...)` macro in `BUILD` and `*.bzl` files (#166), a Gradle test task selected with `tasks.matching { ... }` or over several lines (#159), and a `Makefile` recipe whose `|| true` or `-` belongs to a command continued with `\` (#161). More tests cover `skipTests` in Surefire and Failsafe plugin blocks (#160).
- **More trivial and weakened fluent assertions (`src/analyzer/deep.rs`, `src/analyzer/java.rs`):** `deep/tautology-assert` now flags `assertThat(true).isTrue()` and `assertThat(false).isFalse()` (#170) and `true.Should().BeTrue()` and `false.Should().BeFalse()` (#171). `java/assertion-weakened` ignores `.as(...)`, `.describedAs(...)` and the failure messages of a chain, so a weakened one that also loses its description is found (#168). `deep/dead-guard-or-swallow` flags Ruby's `return if true`. More tests cover FluentAssertions chains (#169) and constant-true returns in Ruby, Java, C# and PHP (#175).
- **More skip forms (`src/analyzer/`):** `added-skip` and `added-conditional-skip` now know `@expectedFailure` in Python (#186), `{ skip: 'reason' }`, `{ skip: cond }`, `test.if(cond)` and `test.todoIf(cond)` in JS/TS (#187), `xdescribe`, `xcontext`, `xexample` and a bare `pending` in Ruby (#188), Pest's `->skip()`, `->only()` and `->todo()` and PHPUnit's `#[Requires...]` attributes in PHP (#189), and JUnit's `@DisabledOnOs`, `@EnabledIfSystemProperty` and other conditions in Java (#190). A changed reason of a Ruby `skip` no longer counts as a new skip, and `test.skipIf(cond)(...)` in place of `test(...)` no longer as a deleted test.
- **Lost cases of parameterized tests (`src/analyzer/cases.rs`):** `deleted-test` now flags a test that stays with fewer cases: `#[case]` and `#[test_case]` in Rust (#185), `@ValueSource`, `@CsvSource`, `@NullSource` and `@EmptySource` in Java (#190), and `[InlineData]`, `[TestCase]` and `[DataRow]` in C# (#191). An edited case, or a list that moves to a data source such as `[MemberData]`, stays clean. A Rust `#[test]` that becomes `#[tokio::test]` is no longer a deleted test.
- **Polyglot skip heuristics & starter presets (`src/lib.rs`, `examples/`):** added Julia (`#178`), Clojure (`#179`), Erlang (`#180`), and OCaml (`#181`) skip heuristics plus negative/comment-only tests (`#176`), `examples/ci/Jenkinsfile` (`#200`), and `cpp-cmake-gtest.toml` / `java-spring.toml` / `dotnet-xunit.toml` presets (`#197`–`#199`).

### Fixed

- **Release workflow macOS timeout (`.github/workflows/release.yml`):** bumped `build.timeout-minutes` from `15` to `35` to match `macos.yml` runner queue headroom.

## [0.22.0] - 2026-12-29

### Added

- **More swallowed failures in `deep/dead-guard-or-swallow` (`src/analyzer/deep.rs`):** now flags a `catch` block that holds only comments, also on one line (`catch (e) { // ignore`), and in JS/TS one that only calls `console.*` after a `try` block with an assertion (#57). It also flags a bare `return` under a constant-true guard (`if True:`, `if (true)`, `if true {`) (#58).
- **Weakened AssertJ and FluentAssertions chains (`src/analyzer/java.rs`, `src/analyzer/csharp.rs`):** `java/assertion-weakened` now flags a value check such as `assertThat(x).isEqualTo(y)` that becomes `.isNotNull()`, `.isPresent()`, `.isNotEmpty()` or `.isInstanceOf(...)` on the same subject (#75), and `csharp/assertion-weakened` flags `x.Should().Be(y)` / `.Equal(...)` that becomes `.NotBeNull()`, `.BeOfType<T>()` or the like (#74). A change that still compares the subject elsewhere stays clean.
- **Skipped tests in build files & Jenkinsfile (`src/analyzer/ci.rs`, `src/diff.rs`):** `ci/workflow-weakened` now scans `pom.xml` (`skipTests`, `skipITs`, `maven.test.skip` set to `true`) (#66), `*.gradle` / `*.gradle.kts` (a test task with `enabled = false` or `exclude`, and `-x test`) (#65), `Makefile` / `*.mk` test targets (`|| true`, `|| exit 0`, `-cargo test`, no-op recipes, runner skip flags) (#67), `Jenkinsfile` / `*.jenkinsfile` (`catchError`, `when { false }`, shell weakenings) (#147), and Bazel `MODULE.bazel` / `*.bzl` (#122). `diff/hidden-unicode` covers these files too.
- **Polyglot skip & deletion heuristics (`src/lib.rs`, `src/diff.rs`, `src/analyzer/mod.rs`):** extended `diff/added-skip` and `diff/test-file-deleted` coverage to Dart, Perl, Haskell, R, Lua, Zig, Scala, and Elixir (#37, #39, #52, #69, #70, #71, #72, #73).
- **HTML print polish & SARIF `ruleIndex` (`src/output.rs`):** added `@media print` stylesheet rules for offline HTML reports (#86) and emitted `ruleIndex` on built-in SARIF v2.1.0 results (#100).
- **Starter presets & docs (`examples/configs/`, `docs/EMBEDDING.md`):** added Google Cloud Build + Bazel quickstart (#151/#154), plus `go-grpc-bazel.toml` (#126), `gemini-cloudbuild.toml` (#125), `vitest-strict.toml` (#55), `python-strict.toml` (#41), and `turborepo.toml` (#40).
- **Expanded test suites:** added offline unit tests for `scripts/gen_report_preview.py` (#143) and `scripts/check_sync.py` (#51), plus Rust tests for `--format hook` escaping (#144), `--policy-base` tightening (#116), `.gemini/settings.json` / `GEMINI.md` (#123, #42), C++ `TEST_P` / `TYPED_TEST` / Catch2 `SKIP` (#145), Azure Pipelines quoted/mixed-case keys (#150), Go subtest/`TestMain` skips (#53), `policy_diff` deterministic fuzz corpus (#80), `baseline.rs` ratchet matching (#47), leading-dash git revision rejection (#50), multi-line Java/C#/PHP empty catch (#48, #49), and SARIF/JSON required fields (#44, #56).
- **Live OSS PR audit (`benchmarks/README.md`):** recorded repeatable read-only scan across 30 merged PRs from `google/googletest`, `protocolbuffers/protobuf`, `abseil/abseil-cpp`, `grpc/grpc`, `BurntSushi/ripgrep`, and `tokio-rs/tokio` (**24/30 clean, 80.0%**) (#43, #121, #153).

## [0.21.0] - 2026-12-29

### Added

- **GitLab CI, CircleCI, Buildkite & Azure Pipelines coverage (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now scans `*.gitlab-ci.yml` (`allow_failure: true`, `when: never`), `.circleci/config.yml`, `.buildkite/*.yml` / `*.yaml` (`soft_fail: true` and inline `soft_fail: [{ exit_status: ... }]`), and `azure-pipelines.yml` / `.yaml` (`continueOnError: true`, `enabled: false`), and names the provider in its message. `diff/hidden-unicode` covers all CI provider files too (#139, #142, #146).
- **CI drop-in recipes (`examples/ci/`):** added copy-paste starter jobs for GitLab CI, CircleCI, Buildkite, and Azure Pipelines (#148).
- **Self-verified no-binary-blob guarantee (`TRANSPARENCY.md`, `scripts/check_sync.py`):** enforces zero `.wasm`/`.bin`/`.dll`/`.so`/`.dylib` blobs and zero `include_bytes!` payloads under `src/`.
- **Social preview & animated demo assets (`docs/`):** added `docs/social-preview.svg`, 1280×640 `docs/social-preview.png`, and pure-CSS animated `docs/demo-blocking.svg` linked in a collapsible `README.md` block.
- **Expanded test coverage:** `diff/hidden-unicode` ranges & BOM edges (#130), offline `scripts/audit_oss_prs.py` unit tests (#131), Rust `matches!` equality guards (#132), `--no-config` malformed TOML (#136), `--list-rules --format json` maturity contract (#138), and `--no-evidence` across all 6 formats + `--fail-on never` receipt verdict (#140).

### Fixed

- **CI keys that open a list item (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now catches `- continue-on-error: true`, `- if: false`, `- when: never`, `- soft_fail: true`, and `- continueOnError: true` (#139, #146).
- **CodeQL Action deprecation (`.github/workflows/`):** upgraded `github/codeql-action/upload-sarif` from `v3` to pinned `v4.39.7` (#141).
- **README sync:** updated jump link and heading from `Rules (52)` to `Rules (56)` and listed `C/C++` plus all 5 CI providers (#137).

## [0.20.0] - 2026-12-28

### Added

- **Trojan Source & invisible Unicode rule (`diff/hidden-unicode`, non-suppressible `error`):** flags bidirectional overrides/isolates (`U+202A`–`U+202E`, `U+2066`–`U+2069`), invisible zero-width/directional marks (`U+200B`–`U+200F`), and mid-file BOMs (`U+FEFF`) in test, policy, test-config, harness, and CI files, rendered with explicit `[U+XXXX]` escapes while keeping normal UTF-8 prose, CJK, and emoji clean (53 total rules).
- **Enterprise & evaluation CLI controls:**
  - `--no-evidence`: redacts `evidence` to `"[redacted]"` and `message` to static rule descriptions across all 6 output formats after analysis and receipt hashing.
  - `--fail-on-truncated`: fails closed (exit `1`, receipt `"verdict": "fail"`) on `diff/line-truncated`, even under `--fail-on error` or `--fail-on never`.
  - `--policy-base <PATH>`: enforces monotonic policy tightening against an org-controlled base config (exit `2` listing every weakening violation) and records `policy_base_sha256` on receipts.
  - `--receipt-bind-binary`: optionally attaches `binary_sha256` to receipts while keeping default 15-key receipts byte-identical when omitted.
- **Native Gemini CLI hook & config scanning:** added `--hook-target gemini` (exit `2` + stderr blocking contract), `.gemini/settings.json` / `GEMINI.md` scanning in `agent/*`, and drop-in `examples/gemini-settings.json`.
- **C++ / GoogleTest, Bazel `BUILD`, and Codex config coverage:**
  - Extended `diff/test-file-deleted` and `diff/added-skip` to cover C++ GoogleTest (`*_test.{cc,cpp,cxx}`, `*_unittest.{cc,cpp,cxx}`, `DISABLED_`, `GTEST_SKIP()`).
  - Extended `ci/workflow-weakened` to cover Bazel `BUILD`/`BUILD.bazel` `tags = ["manual"]` and net deleted `*_test(...)` targets.
  - Extended opt-in `agent/*` checks to `.codex/config.toml` (`approval_policy = "never"`, `sandbox_mode = "danger-full-access"`) and fixed comma/bracket delimiter parsing for JSON/TOML MCP arrays.
- **Supply chain, fuzzing & governance docs:** full 40-char SHA/digest pinning, `cargo-deny` in CI, CycloneDX/SPDX SBOMs + SLSA provenance bundle (`multiple.intoto.jsonl`), `cargo-fuzz` + ClusterFuzzLite workflow, expanded `.github/CODEOWNERS`, `docs/STABILITY.md`, `docs/COMPLIANCE.md`, and `docs/EMBEDDING.md`.
- **Drop-in ecosystem examples & community PRs:** `examples/cloudbuild.yaml`, `examples/PRESUBMIT.py`, `examples/configs/bazel-monorepo.toml`, `examples/configs/rust-workspace.toml` (#114), `examples/codex-hooks.json`, hardened `examples/configs/eval-harness.toml`, `$GITHUB_STEP_SUMMARY` recipe (#110), and expanded regression/boundary tests (#107–#109, #111–#113).

### Fixed

- **Rust `matches!` equality-guard & nearest-line pairing (`src/analyzer/rust.rs`):** pairs removed `assert_eq!`/`assert_ne!` with the nearest added `assert!` instead of popping from EOF, and recognizes non-wildcard, non-self-comparison `assert!(matches!(..., pat if lhs == rhs))` as preserving equality strength (eliminating the `openai/codex#71239` refactor flag).
- **C++ diff hunk parsing (`src/diff.rs`):** ensured `should_skip_path()` keeps hunk bodies for C++ GoogleTest files and Bazel `BUILD`/`BUILD.bazel` files.
- **macOS CI queue stability (`.github/workflows/macos.yml`):** scoped triggers to test inputs and prevented push queue evictions while cancelling superseded PR runs.
- **Earlier analyzer hardening (`b15664d`):** catches emptied `pytest.mark.parametrize` / JS `.each`, `//go:build ignore` in Go tests, `#[cfg(not(test))]` in Rust test scope, and doc-test `ignore` fences.

## [0.19.0] - 2026-12-28

### Added

- **Scannable Test-Changes Inventory summary (`src/output.rs`, #98):** `--format markdown` now displays a deterministic, outcome-grouped summary line (**`deleted` · `skipped` · `weakened` · `suppression` · `snapshot/harness` · `ci/policy` · `other`**) above the detailed findings table for fast PR review and `$GITHUB_STEP_SUMMARY`.
- **Dedicated strictly blocking macOS CI workflow (`.github/workflows/macos.yml`):** isolates `macos-latest` from the fast Linux/Windows `CI` matrix with zero `continue-on-error` and a separate **macOS CI** badge in `README.md`.
- **Community issue templates (`.github/ISSUE_TEMPLATE/`):** added `false_positive.yml`, `language_request.yml`, and `config.yml`.
- **Expanded test coverage (145 passing tests):** unit tests for `src/rules.rs` invariants (#91), `src/demo.rs` output formats (#93), `src/config.rs` globs & invalid configs (#89, #96), `src/diff.rs` CRLF/quoted/mode-only boundaries (#90), `src/mcp.rs` schema/error/EOF handling (#97), and `src/output.rs` HTML XSS escaping & strict CSP (#99).

### Changed

- **Performance (`src/analyzer/deep.rs`, #87):** removed per-line `Vec` allocation in `is_empty_test_body_line` via borrowed slice + `.take(6)`.
- **Documentation & progressive disclosure (`README.md`, `AGENTS.md`):** added jump-link TOC, baseline comparison rows (**Code coverage**, **`git diff`**, **LLM PR review**), drop-in `$GITHUB_STEP_SUMMARY` (#88) and `--staged --format hook` (#95) recipes, synced `## Rules (52)` (`deep/dead-guard-or-swallow`), and persisted cross-device OSS contribution rules in `AGENTS.md`.

## [0.18.0] - 2026-12-28

### Added

- **Cross-language control-flow neutralization check (`deep/dead-guard-or-swallow`, `strict` / opt-in):** detects added constant-false dead guards (`if False:`, `if (false)`, `if false`), indentation-aware unconditional early `return` / `return;` before remaining assertions, Python `with suppress(...)` / `with contextlib.suppress(...)`, and single-line or multi-line empty `catch {}` blocks in test files (zero-regex, allocation-light single-pass design; adversarial patches `29`–`34`).
- **CI & runner-config hardening (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now catches `cargo test --exclude`, `pytest --ignore` / `--ignore-glob`, and `pyproject.toml` `norecursedirs` (adversarial patches `35`–`37`).
- **Infinite numeric tolerance detection (`src/analyzer/python.rs`):** `python/tolerance-loosened` now catches `float("inf")` / `math.inf` / `np.inf` in `pytest.approx` / `math.isclose` / `allclose` even without a matching removed finite tolerance (adversarial patch `38`).
- **Removed `assert!` / `debug_assert!` detection (`src/analyzer/rust.rs`):** `rust/assertion-weakened` now flags deleted weak assertions in test scope when no replacement assertion is added (adversarial patch `39`).

## [0.17.1] - 2026-12-27

### Changed

- **Coordinated `tree-sitter` upgrade:** bumped `tree-sitter` (`0.24.7` → `0.27.3`), `tree-sitter-c-sharp` (`0.25.1`), `tree-sitter-go` (`0.25.0`), `tree-sitter-javascript` (`0.25.0`), `tree-sitter-php` (`0.26.0`), `tree-sitter-python` (`0.25.0`), and `tree-sitter-rust` (`0.24.2`). Grouped future `tree-sitter*` updates in `.github/dependabot.yml`.

### Added

- **Tighter CI bypass detection (`src/analyzer/ci.rs`):** `ci/workflow-weakened` now catches `cargo test --skip`, `pytest -k "not ..."` / `'not ...'`, and tight `||:` (with adversarial patch `27`).
- **Expanded `deep/operator-overload-in-test` (`src/analyzer/deep.rs`):** added Rust (`impl PartialEq for` / `impl Eq for`), Ruby (`def ==(` / `def !=(`), and Java (`public boolean equals(`) checks (with adversarial patch `28`).
- **Release-version consistency test (`tests/config.rs`):** `release_versions_stay_in_sync` guards `Cargo.toml`, `server.json`, `wrappers/npm/package.json`, `wrappers/pypi/pyproject.toml`, `wrappers/pypi/testwash_cli.py`, and `Formula/testwash.rb`.

### Fixed

- **Wrapper hardening & version drift:** `wrappers/pypi/testwash_cli.py` now reads `importlib.metadata.version("testwash")` (fallback updated from `0.16.3` to `0.17.1`); `wrappers/npm/bin/testwash.js` enforces HTTPS-only redirects and verifies extracted binary stays inside the cache directory.

## [0.17.0] - 2026-12-26

### Added

- **User-defined `[[custom_rules]]` in `testwash.toml` (closes #29):** plain literal/substring rules with optional `severity`, `paths` globs, and `message` — zero regex backtracking, zero new crates, zero LLM. Works for any language or custom skip registry (e.g., Django's `django_test_skips`), including under `profile = "fast"`.
- **Shared test-harness check (`diff/harness-modified`):** flags edits, additions, or deletions to `conftest.py`, `vitest.setup.*`, `jest.setup.*`, `setupTests.*`, `spec_helper.rb`, `rails_helper.rb`, `test_helper.rb`, `testmain_test.go`, `tests/**/bootstrap.php`, and `tests/common/mod.rs` (`Warning` in `standard`, `Error` in `strict`), plus adversarial patch `25`.
- **Opt-in operator-overloading check (`deep/operator-overload-in-test`):** catches Python `def __eq__(` / `__ne__(` / `__bool__(` and JS/TS `valueOf` overrides added in test files (`strict` / opt-in), plus adversarial patch `26`.
- **Machine-readable rule catalog (`--list-rules --format json`):** outputs every built-in and custom rule with `id`, `name`, `default_severity`, `active`, and `description`.
- **5 validated starter `testwash.toml` presets (`examples/configs/`):** `library`, `sdk-codegen`, `monorepo-web`, `eval-harness`, and `legacy-ratchet`.
- **Contributor & architecture polish:** extracted `src/analyzer/deep.rs` from `src/lib.rs`, added `docs/ADDING-A-RULE.md`, added explicit scope/non-goal statement to `README.md`, added multi-commit salami-slicing and Codex non-empty stderr regression tests, and upgraded GitHub Pages (`docs/index.html`).

### Fixed

- **Codex `.codex/hooks.json` schema:** added the required outer `"hooks": { ... }` wrapper across `.codex/hooks.json`, `docs/HOOKS.md`, and `README.md` (with Windows `Stop` / `timeout` / non-empty stderr tips referencing `openai/codex#68409`, `#68411`, `#70575`, `#63830`).
- **Vitest `describe.runIf`:** added `describe.runIf` parity next to `it.runIf` / `test.runIf` in `src/analyzer/js.rs`.

## [0.16.4] - 2026-12-26

### Added

- **Opt-in early-exit bypass rule (`deep/early-exit-bypass`):** catches zero-exit harness-escape calls (`sys.exit(0)`, `os._exit(0)`, `process.exit(0)`, `std::process::exit(0)`, `os.Exit(0)`, `System.exit(0)`, `Environment.Exit(0)`, `exit(0)`, `die(0)`) added inside test files (`strict` / opt-in).
- **Opt-in production test-env branch rule (`deep/prod-test-env-branch`, closes #27):** flags newly added branches on test-only flags (`PYTEST_CURRENT_TEST`, `NODE_ENV === 'test'`, `cfg!(test)`, `flag.Lookup("test.v")`) inside production source files.
- **Conditional JS/TS skip rule (`js/added-conditional-skip`):** classifies dynamic Vitest `.skipIf(cond)` / `.runIf(cond)` guards as warnings in `standard` (errors in `strict`), while keeping static bypasses (`.skipIf(true)`, `.runIf(false)`) as unconditional `js/added-skip` errors.
- **Kotlin & Swift skip heuristic (`diff/added-skip`, closes #28):** flags added `@Ignore`/`@Disabled` in `.kt`/`.kts` and `XCTSkip`/`withKnownIssue` in `.swift` test files.
- **Benchmark & discoverability upgrades:** added `.gitattributes` (`*.patch text eol=lf`), `extra_args` support in `benchmarks/run.py`, adversarial patches `23` and `24` (now 24 adversarial / 90 manifest entries), SEO/OpenGraph/JSON-LD metadata, `docs/llms.txt`, `docs/sitemap.xml`, `docs/robots.txt`, and **Research Context** citations (`ImpossibleBench`, `EvilGenie`, `AdhereBench`, `CATCH`).

### Fixed

- **Non-code fixture renames (`src/analyzer/mod.rs`):** `diff/test-file-renamed` now requires the source path to be a code test file, fixing false positives on versioned `.json` fixture renames inside `tests/fixtures/` (found on `seqframe/seqframe#622`).
- **Python async empty test bodies (`src/lib.rs`):** `deep/empty-test-body` now matches `async def test_*(): pass` in addition to `def test_*` (found on `openai/openai-python#4551`).
- **Guarded `pytest.skip(...)` (`src/analyzer/python.rs`):** classifies `pytest.skip(...)` inside `if`/`except` blocks as `python/added-conditional-skip` (found on `anthropics/claude-agent-sdk-python#1659`).

## [0.16.3] - 2026-12-26

### Added

- **Cross-file skip alias tracking (`src/analyzer/aliases.rs`, `#11`):** diff-only Pass-0/Pass-1 tracker catching TS/JS (`export const later = it.skip`) and Python (`skip_flaky = pytest.mark.skip(...)` / helper functions) skip aliases across files in the same diff.
- **Zero-dependency MCP stdio server (`--mcp`, `src/mcp.rs`, `server.json`):** exposes `check_diff` and `list_rules` over newline-delimited JSON-RPC 2.0 with zero new crates.
- **Mocked-out subject detection (`deep/mocked-subject`, `#12`):** `strict` warning catching Python and JS/TS tests that mock/stub a target matching the test file's subject name with a hardcoded return value.
- **Opt-in agent/MCP config checks (`src/analyzer/agent_config.rs`, `#14`):** `agent/unpinned-mcp-package`, `agent/wildcard-tool-permission`, and `agent/hook-disabled` (off by default across all profiles).
- **Opt-in isolated verification tier (`--verify --allow-exec --runner`, `src/verify.rs`, `#15`):** runs tests in ephemeral `git worktree` checkouts of `base` and `head` and emits a SHA-256-linked `VerifyReceipt` (`regression_proven`).
- **GitHub Pages homepage (`docs/index.html`) & Homebrew tap (`Echolonius/homebrew-tap`).**

## [0.16.2] - 2026-12-26

### Added

- **Native AI-agent hook targets (`--hook-target`):** added `generic`, `claude-code` (exit `2` + stderr blocking), `codex` (exit `2` + stderr blocking), `cursor`, `copilot`, and `aider` output/exit contracts in `src/output.rs` and `src/main.rs`.
- **Agent & plugin manifests:** added `.claude-plugin/marketplace.json`, `.codex/hooks.json`, `AGENTS.md`, `docs/HOOKS.md`, `docs/SCHEMAS.md`, `.github/CODEOWNERS`, `.github/dependabot.yml`, and `examples/reusable-testwash.yml`.
- **Packaging & CI trust:** added `[package.metadata.binstall]` to `Cargo.toml`, OCI labels to `Dockerfile`, `receipt-file` and `verify-provenance` inputs + Linux ARM64 prebuilt lookup in `action.yml`, OpenSSF Scorecard workflow, opt-in Codex PR review workflow, and strict `dogfood` PR gate in CI.
- **Benchmarks & tests:** added Ruby/PHP adversarial patches (`19`–`22`, now 22 adversarial / 88 manifest entries) and 10 new edge-case tests for `ci/workflow-weakened` and `diff/policy-weakened`.

### Fixed

- Added missing `"ruby"` and `"php"` prefixes to `is_valid_rule_selector` in `src/config.rs`.
- Hardened `wrappers/npm/bin/testwash.js` (PowerShell quoting + `-LiteralPath`), `wrappers/pypi/testwash_cli.py` (safe tar extraction), `scripts/install.sh` (Linux ARM64 + TLS 1.2 + exact `awk` checksum match), `scripts/install.ps1` (TLS 1.2 + hex check + `-LiteralPath`), and `action.yml` (version validation + `--locked` fallback + exact `awk` checksum match).
- Tightened `is_tautology_line` (`assert x == x`, `or True`, `expect(x).toBe(x)`), `is_empty_test_body_line` (Java, C#, Ruby, PHP), and disallowed inline `testwash:allow` from silencing `ci/workflow-weakened` under `strict`.
- Fixed stale docs across `README.md`, `SECURITY.md`, `TRANSPARENCY.md`, `CONTRIBUTING.md`, `docs/STATUS.md`, and `ROADMAP.md`; removed outdated `docs/launch-drafts.md`.

## [0.16.1] - 2026-12-26

### Added

- **Snapshot file modification warning (`diff/snapshot-modified`, `Severity::Warning`):** flags modified or deleted `.snap` snapshot files in `collect_diff_hygiene_findings` while leaving newly added `.snap` files clean.
- **Deleted test file detection (`diff/test-file-deleted`):** flags deleted test files for languages without dedicated AST parsers (`.dart`, `.swift`, `.kt`, `.kts`, `.m`, `.mm`, `.scala`, `.ex`, `.exs`).
- **Test-runner config weakening checks (`src/analyzer/ci.rs`, `src/diff.rs`):** inspects `package.json` (`"test"` no-op/empty/swallowing scripts), `vitest.config.*`/`jest.config.*` (`exclude`, `testPathIgnorePatterns`, `passWithNoTests: true`), and `pytest.ini`/`pyproject.toml`/`setup.cfg`/`tox.ini` (`--ignore`, `--ignore-glob`, `--deselect`).

### Fixed

- **JavaScript / Node test bypasses (`src/analyzer/js.rs`, `src/lib.rs`):** closed the remaining gaps surfaced by `njeybe/nativ#126`:
  - `node:test` option-object skips (`{ skip: true }`, `{ only: true }`, `{ todo: true }`).
  - Bare early `return;` / `return undefined;` inside `test()`/`it()` callbacks with subsequent statements.
  - `assert.equal(1, 1)` (plus `strictEqual`/`deepEqual`/`deepStrictEqual` self-comparisons) under `profile = "strict"`.

## [0.16.0] - 2026-12-26

### Added

- **Semantic policy-weakening rule (`diff/policy-weakened`, `src/policy_diff.rs`):** non-suppressible error rule that inspects `testwash.toml` diffs semantically — flags downgraded `profile` (including deleted `profile = "strict"`), loosened `fail_on`, re-enabled/deleted `allow_inline_comments`, raised/removed `max_errors`/`max_warnings` (including TOML numeric underscores like `1_000`), disabled `[languages]` (and dotted `languages.*`), weakened/disabled `[rules]` (and dotted `rules.*`), added `ignore` globs, and deleted or renamed-away policy/baseline files. Comments, whitespace, tightening edits, and removed `ignore` globs stay clean.
- **Deterministic verification receipt (`--receipt <PATH>`, `src/receipt.rs`):** writes a timestamp-free, atomically created JSON evidence artifact on both pass and fail runs (`schema_version: 1`, `policy_sha256`, `diff_sha256`, finding counters, `policy_modified`, `policy_weakened`, `ci_weakened`, `verdict`) using a pure-Rust, zero-allocation streaming FIPS 180-4 SHA-256 implementation (**0 new dependencies**).
- **Incoming PR validation checklist (`docs/OPERATIONS.md`):** documented maintainer hygiene for untrusted diffs/issues (no blind execution, hidden Unicode/bidi screening, self-gating with `testwash`, reproducible local verification).

### Changed

- **CI workflow weakening (`src/analyzer/ci.rs`):** now also catches Maven test-skip flags (`-DskipTests`, `-Dmaven.test.skip=true`).
- **Expanded Ruby & PHP real-world audit (`benchmarks/manifest.json`, closes #10):** audited 20 additional real merged OSS PRs (`rubocop/rubocop` 10/10 clean, `sebastianbergmann/phpunit` 4/4 clean, `laravel/framework` 5/6 clean + 1 genuine `php/added-skip` catch on `#63076`, **0 false positives**). Manifest now pins **80 patches** (14 checked-in adversarial + 66 external OSS PRs).

## [0.15.0] - 2026-12-26

### Added

- **Ruby analyzer (`src/analyzer/ruby.rs`):** powered by `tree-sitter-ruby = "0.23.1"`, adding `ruby/deleted-test` (Minitest `def test_*`, RSpec `it`/`specify`), `ruby/added-skip` (`skip`, `xit`, `xspecify`, `pending`, `skip:`), and `ruby/assertion-weakened` (`assert*`, `refute*`, `expect().to`/`not_to`, with expected-value update matching and self-comparison decoy rejection).
- **PHP analyzer (`src/analyzer/php.rs`):** powered by `tree-sitter-php = "=0.23.11"`, adding `php/deleted-test` (`function test*`, `#[Test]`), `php/added-skip` (`markTestSkipped`, `markTestIncomplete`), and `php/assertion-weakened` (PHPUnit `assert*`/`fail`, with expected-value update matching and self-comparison decoy rejection).
- **Distribution & install wrappers:** minimal distroless `Dockerfile` + `.dockerignore`, Homebrew formula (`Formula/testwash.rb`), and checksum-verifying zero-dependency wrappers for npm (`wrappers/npm/`) and PyPI (`wrappers/pypi/`).
- **Real-world Ruby/PHP audit (20 merged PRs):** `rails/rails` 5/5 clean, `laravel/framework` 5/5 clean, `symfony/symfony` 5/5 clean, `rspec/rspec-core` 4/5 clean + 1 real relaxed constraint (`#3114`) caught — **0 false positives**.
- **Engineering write-up (`docs/engineering-writeup.md`)** and updated `ROADMAP.md`.

### Changed

- **Java skip-edit cancellation (`src/analyzer/java.rs`):** keys `@Disabled`/`@Ignore` on `(annotation_name, method_name)` when the enclosing method is visible, falling back to `(annotation_name, annotation_arg)` so un-disabling one test cannot hide disabling another test in the same diff.
- **Expanded benchmark manifest (`benchmarks/manifest.json`):** now tracks **60 patches** (14 checked-in adversarial patches across Rust, Python, TS/JS, Go, Java, C#, CI, and policy — **14/14 caught, 4.12 ms p50** — plus 46 SHA-256-pinned real merged OSS PRs).
- **README & repo cleanup:** synced all 38 rules in `README.md`, removed unreferenced `docs/report-preview.png`, and added a widened-matcher regression test in `tests/rigor.rs`.

## [0.14.1] - 2026-12-26

### Fixed

- **Deleted test file noise reduction (`src/analyzer/mod.rs`):** when a file is completely deleted (`is_deleted`) and already reports surviving `*/deleted-test` findings after cross-file move cancellation, redundant `*/assertion-weakened` findings from that same file are dropped across all 6 languages. Safety net preserved: deleted files with no surviving `deleted-test` findings (e.g., deleted assertion helpers or moved tests that quietly dropped an assertion) still report `*/assertion-weakened`.
- **C# & Java skip-edit cancellation (`src/analyzer/csharp.rs`, `src/analyzer/java.rs`):** editing an unrelated parameter on an already-skipped C# attribute (e.g. adding `DisableParallelization = true` to `[Fact(..., Skip = "maybe?")]`, caught against `xunit/xunit#3598`) or updating an existing Java `@Disabled(...)` reason no longer triggers a false-positive `added-skip`. C# skip cancellation keys on `(attribute_name, Skip=...)` so un-skipping one test cannot silently hide newly skipping another test with a different reason.
- **Regression & harshening tests (`tests/rigor.rs`):** added `java_and_csharp_modifying_existing_skip_is_not_flagged`, `deleted_test_file_suppresses_redundant_assertion_noise_but_keeps_safety_net`, and `harshening_regression_skip_swap_and_deleted_move_assertion_drop`.

## [0.14.0] - 2026-12-26

### Added

- **Java analyzer (`src/analyzer/java.rs`, closes #1):** powered by `tree-sitter-java = "0.23"`, adding `java/deleted-test` (`@Test`, `@ParameterizedTest`, `@RepeatedTest`, `@TestFactory`, `@TestTemplate`), `java/added-skip` (`@Disabled`, `@Ignore`), and `java/assertion-weakened` (JUnit/AssertJ/Hamcrest assertions with expected-value update matching and self-comparison/literal decoy rejection).
- **C# / .NET analyzer (`src/analyzer/csharp.rs`, closes #3):** powered by `tree-sitter-c-sharp = "=0.23.1"` (ABI 14 compatible with `tree-sitter 0.24`), adding `csharp/deleted-test` (`[Fact]`, `[Theory]`, `[Test]`, `[TestCase]`, `[TestMethod]`), `csharp/added-skip` (`Skip = ...`, `[Ignore]`, `Assert.Ignore`), and `csharp/assertion-weakened` (xUnit/NUnit/MSTest assertions with expected-value update matching and self-comparison/literal decoy rejection).
- **Config & deep-check wiring:** added `[languages] java` and `[languages] csharp` toggles, `java/*` and `csharp/*` wildcard selectors, `fast`-profile inclusion, and Java/C# tautology patterns in `src/lib.rs`.

## [0.13.0] - 2026-12-26

### Added

- **Reproducible benchmark suite (`benchmarks/`):** 10 checked-in adversarial AI-agent test-weakening patches (`benchmarks/adversarial/`), SHA-256-pinned `benchmarks/manifest.json` (10 adversarial + 27 unique real merged OSS PRs), stdlib-only Python 3 runner (`benchmarks/run.py`), and `benchmarks/README.md`.
- **Trust & community files:** added `SECURITY.md`, `CODE_OF_CONDUCT.md`, `.github/ISSUE_TEMPLATE/{bug_report,feature_request}.yml`, and `.github/PULL_REQUEST_TEMPLATE.md`.
- **Multi-OS CI & ARM64 Linux release target:** `.github/workflows/ci.yml` now runs `cargo test --locked --all-targets` across `ubuntu-latest`, `macos-latest`, and `windows-latest` (with `--locked` on clippy and smoke checks); `.github/workflows/release.yml` adds native `ubuntu-24.04-arm` (`aarch64-unknown-linux-gnu` / `testwash-linux-aarch64.tar.gz`).

### Changed

- Updated `README.md` benchmark section with exact measured `v0.13.0` results (37 evaluated, **100.0% recall**, **91.7% precision**, **3.8% FPR**, **10.26 ms p50 / 67.42 ms p95**, `6.88 MB` stripped Windows GNU release binary).

## [0.12.0] - 2026-12-26

### Security

- **Active hunk header-hijack fix (`src/diff.rs`):** tracks remaining hunk line counts (`old_rem`/`new_rem`) so removed `-- ` (`--- `) and added `++ ` (`+++ `) lines inside hunk bodies can never overwrite `new_path` or split/drop the rest of a file.
- **Policy/truncation bypass fix (`src/lib.rs`):** inline `testwash:allow` comments can no longer suppress `diff/policy-modified` or `diff/line-truncated`.
- **Quoted `diff --git` header decoding (`src/diff.rs`):** honors escaped quotes/backslashes and passes raw quoted slices to `strip_diff_prefix` so C-style escapes are decoded.
- **Threshold gate fix (`src/config.rs`):** `Config::should_fail` continues enforcing `fail_on` for any severity that does not have an explicit `max_errors` / `max_warnings` threshold.
- **Pre-commit hook coverage (`.pre-commit-hooks.yaml`):** switched to `always_run: true` so commits touching `testwash.toml`, baseline JSON, or renamed-to-non-code files are still checked.

### Fixed

- **`--enable-rule` wildcards (`src/main.rs`):** expands `"*"` and `"lang/*"` to each matching rule's own default severity instead of downgrading Error rules to Warning.
- **CLI & I/O hardening (`src/main.rs`):** rejects empty `--base ""` / `--head ""`; `write_atomic` creates missing parent directories automatically.
- **Rust analyzer (`src/analyzer/rust.rs`):** empty `#[ignore = ""]` remains `rust/added-ignore` (Error); catches `#[cfg_attr(..., ignore)]`, `#[cfg(all(false))]`, `#[cfg(any(false))]`, `#[cfg(all(any()))]`, and qualified macros (`std::assert_eq!`, `pretty_assertions::assert_eq!`).
- **Python analyzer (`src/analyzer/python.rs`):** blocks `assert x == y or True` cancellation; catches `pytest.xfail(...)`, module-level `pytestmark = pytest.mark.skip(...)`, and literal `@pytest.mark.skipif(True, ...)` / `@unittest.skipUnless(False, ...)` as unconditional `python/added-skip` (Error).
- **JS/TS analyzer (`src/analyzer/js.rs`):** includes `.not`/`.resolves`/`.rejects` polarity in `strong_added_keys` so negation flips cannot cancel; catches `test.fixme`, `describe.fixme`, `it.fails`/`failing`, `it.skipIf`/`runIf`, and template-literal ``it[`skip`]`` / ``test[`only`]``.
- **Go analyzer (`src/analyzer/go.rs`):** avoids cancelling swapped `actual` on arbitrary literal `expected` values; adds `NotEqual`, `Contains`, `Len`, `Empty`, `NotEmpty`, `JSONEq`, `ErrorIs`, `ErrorAs`, `Panics`, `ElementsMatch`; catches parameter-renamed/suite skips (`tt.Skip`, `s.T().Skip`).
- **CI analyzer (`src/analyzer/ci.rs`):** quote-aware `#` comment stripping so `echo "step #1" && pytest || true` is caught; handles spaces before `:`, `if: ${{ !true }}`, `if: 0`, `set +o errexit`, `; :`, `|| return 0`, and test no-op flags (`--passWithNoTests`, `--collect-only`, `--no-run`, `go test -run ^$`).

### Changed

- Synced `README.md`, `TRANSPARENCY.md`, `ROADMAP.md`, and `action.yml` to `v0.12.0` (exact 26-rule count, added `profile`/`baseline`/`write-baseline` inputs to `action.yml`, removed stale v0.1.0 JS alias limitation, added Codex `AGENTS.md` and Claude Code `--format hook` snippets).

## [0.11.0] - 2026-12-26

### Fixed

- **Self-comparison & wildcard cancellation blocked (`R2-1`):** `assert_eq!(x, x)`, `assert x == x`, `expect(x).toBe(x)`, `expect(x).toEqual(expect.anything())`, and `assert.Equal(t, x, x)` can no longer cancel a removed assertion during same-subject matching across Rust, Python, JS/TS, and Go. Legitimate expected-value updates (e.g., `add(2, 2), 5` → `4`) remain clean.
- **JS `.todo` deduplication (`R2-2`):** only hard skips/focuses (`.skip`, `.only`, `xtest`, `xit`, `xdescribe`) deduplicate `js/deleted-test`; replacing a real test with `.todo` now reports both `js/deleted-test` and `js/added-todo`.
- **Rust production assertion gating (`R2-3`):** `out_removed_asserts` is now gated by `in_test_scope`, so deleting `assert_eq!` / `debug_assert_eq!` in pure production Rust code no longer triggers a false `rust/assertion-weakened` error.
- **Python tolerance parsing (`R2-4`):** handles spaces around `=` (e.g., `pytest.approx(3.14, rel = 1e-6)`) and also detects loosened `rel_tol`, `abs_tol`, `rtol`, and `atol` in `isclose`/`allclose` calls.
- **Go cleanup (`R2-6`):** removed dead `_unused_node_ref` helper and unused `Node` import from `src/analyzer/go.rs`.

### Added

- **`--stats` CLI flag (`V1`):** prints a single stderr summary line (`files`, `duration_ms`, `findings`, `suppressed`, `baselined`) with zero overhead when disabled.
- **Deterministic fuzz/invariant tests (`V2`):** added zero-dependency fuzz/invariant tests in `tests/rigor.rs` verifying zero panics and determinism across mutated diffs, `glob_match`, and `Baseline::filter_findings`.
- **Expanded CI smoke tests (`V3`):** `.github/workflows/ci.yml` now also smoke-tests `--format hook` and `--write-baseline`.

## [0.10.0] - 2026-12-26

### Security

- **Cross-file cancellation hardening:** only active test files (`is_test_path`) can cancel deleted tests or assertions across files, preventing spoofing via dead copies in non-test files.
- **Git diff path parsing:** added C-style octal/escape decoding for quoted non-ASCII paths (e.g., `tests/test_\303\251.py`) and balanced matching for paths literally containing `" b/"`.
- **Hardened `strict` deep checks:** `deep/tautology-assert` now catches compact spacing (`assert 1==1`), extra parens, and trailing messages (`assert True, "ok"`). `deep/empty-test-body` now catches Python `pass` after comments/docstrings, JS `async () => {}`, and multiline empty `it("...", () => {\n})`.
- **Language evasion fixes:** catches Rust `#[cfg(not(all()))]`, Python `raise unittest.SkipTest(...)` / `SkipTest(...)`, and JS/TS bracket-indexed `it["skip"]` / `test["only"]` / `describe["skip"]`.

## [0.9.0] - 2026-12-26

### Security

- **`action.yml` checksum verification:** verifies `SHA256SUMS.txt` before extracting or running the downloaded binary (refuses unverified binaries and hard-fails on checksum mismatch).
- **Policy/baseline tamper detection (`diff/policy-modified`, warning):** flags PR edits to `testwash.toml` or `.testwash-baseline.json` so a PR cannot silently disable its own checks.
- **Line-padding bypass fix (`diff/line-truncated`, warning):** emits a warning whenever a diff line in a test file exceeds the 8 KiB cap instead of silently dropping it.
- **Comment-only `testwash:allow` parsing:** quote-aware scanner ensures URLs or strings containing `//` / `#` and `testwash:allow` cannot suppress real findings.
- **Build/dist test blind-spot fix:** active test files nested under `build/` or `dist/` (e.g., `src/build/auth_test.go`) are no longer silently skipped.
- **Expanded `ci/workflow-weakened` detection:** catches `continue-on-error: ${{ true }}`, `continue-on-error: yes`, `if: false`, `|| exit 0`, `; true`, `; exit 0`, `|| :`, and `set +e`.
- **Hardened `write_atomic`:** uses `create_new(true)` with a unique timestamped temp name to prevent symlink-overwrite races in shared directories.
- **Git revision guard:** rejects `--base` / `--head` values starting with `-`.
- **Glob pattern length cap:** limits `include`/`ignore` patterns to 512 chars to bound DP memory allocation.
- **`.test.mts` / `.test.cts` / `.spec.mts` / `.spec.cts`:** added to `is_test_path`.

## [0.8.0] - 2026-12-26

### Added

- **Agent-hook output format (`--format hook`):** emits a compact, single-line JSON decision payload (`decision: "allow" | "block"`, `summary`, counts, and slim `findings` without verbose `evidence`) whose `decision` always matches the configured exit code (`0`/`1`).
- **Signed build provenance attestations (`actions/attest-build-provenance@v2`):** every release archive and `SHA256SUMS.txt` can now be verified directly via `gh attestation verify <archive> --owner Echolonius`.

## [0.7.0] - 2026-12-26

### Added

- **`.pre-commit-hooks.yaml` and `--staged` flag:** run `testwash` directly on staged git changes (`git diff --cached`) on every local commit without shell pipes.
- **Baseline / ratchet mode (`--baseline`, `--write-baseline`, and `baseline = "..."` in `testwash.toml`):**
  - Line-number-independent deterministic JSON format (`version: 1`) keyed by `(rule_id, file, normalized_evidence)`.
  - Multiset matching so duplicate identical weakenings beyond the baselined count still fail CI.
  - Visible `baselined` count reported in `text`, `markdown`, `html`, and `json` outputs so nothing is ever hidden silently.

## [0.6.0] - 2026-12-26

### Added

- **One-line checksum-verified installers** (`scripts/install.sh` for Linux/macOS and `scripts/install.ps1` for Windows PowerShell 5.1+) verifying `SHA256SUMS.txt` before installing (closes `#2`).
- **`deep/empty-test-body` rule** (enabled in `--profile strict`, or manually via `[rules]`): catches empty/pass-only test bodies across Rust, Python, JS/TS, and Go.
- **`ROADMAP.md`:** long-term enterprise roadmap covering org-wide policy packs, baseline/ratchet mode, build provenance attestations, optional `testwash verify` tier, and stability contracts.
- Ready-to-copy GitHub **PR comment workflow** snippet using `--format markdown` in `README.md`.

## [0.5.0] - 2026-12-26

### Added

- **Deterministic scan-depth profiles (`--profile fast|standard|strict` and `profile = "..."` in `testwash.toml`):**
  - `fast`: hard blockers only (deleted tests, hard skips, CI weakening, renamed test files).
  - `standard` *(default)*: full ruleset at default severities.
  - `strict`: promotes documented skips/warnings to errors, enables `deep/tautology-assert`, and disables inline `testwash:allow` bypasses by default.
- **`deep/tautology-assert` rule** (enabled in `strict`, or manually via `[rules]`): catches added constant-truth and self-comparing assertions (`assert True`, `assert 1 == 1`, `assert_eq!(x, x)`, `expect(true).toBe(true)`, `assert.Equal(t, 1, 1)`).
- **Visible `suppressed` count** in `Summary`, text, and Markdown outputs whenever `testwash:allow` suppresses a finding — so inline comments can never silently hide alerts.

## [0.4.0] - 2026-12-26

### Added

- **CI workflow weakening rule** (`ci/workflow-weakened`, warning): catches newly added `continue-on-error: true` and `|| true` in `.github/workflows/*.yml` / `*.yaml` (ignoring comments).
- **JS/TS variable-alias tracking (`FN-12`):** catches `const skipIt = it.skip; skipIt(...)` and equivalent `.only` aliases inside a file.
- **Inline escape hatch (`testwash:allow`):** honor `// testwash:allow`, `# testwash:allow`, or `/* testwash:allow` on the flagged line or the line immediately above (disable globally via `allow_inline_comments = false` in `testwash.toml`).
- **PR-ready Markdown output (`--format markdown`):** compact escaped table suitable for GitHub pull request comments.
- **Git root auto-discovery:** `--base`/`--head` automatically resolves `git rev-parse --show-toplevel` when invoked from a subdirectory.

## [0.3.1] - 2026-12-26

### Fixed

- Go `assert.Equal` / `require.Equal` modernization refactors that keep the same non-trivial expected value (e.g., `atomic.LoadInt32(&x)` → `x.Load()`) no longer trigger false positives (`gin-gonic/gin#5015` dropped from 16 errors to 1).

### Changed

- Updated `README.md` benchmarks with Go results across `cli/cli` and `gin-gonic/gin` (**27 total real merged PRs**, `6.68 MB` binary).
- Added automated `crates.io` publishing to `.github/workflows/release.yml` using `CARGO_REGISTRY_TOKEN`.

## [0.3.0] - 2026-12-26

### Added

- **Go language support** (`tree-sitter-go`): `go/deleted-test`, `go/added-skip`, and `go/assertion-weakened` (with same-subject `assert.Equal` / `require.Equal` expected-value update support, `[languages] go = true`, and `"go/*"` wildcard).
- **16-bit monochrome HTML report** (`--format html`): crisp retro monospace typography, smooth black/grey/white gradient, high-contrast badges, strict CSP (`default-src 'none'`), and refreshed [`docs/report-preview.png`](docs/report-preview.png).
- **`TRANSPARENCY.md`:** living self-verification guide mapping every guarantee directly to source files for humans and AI agents.
- **"For AI Coding Agents"** section in `README.md`.

## [0.2.0] - 2026-12-26

### Added

- Optional `testwash.toml` configuration with per-rule toggles (`error`/`warn`/`off`), language wildcards (`"python/*"`, `"*"`), `[languages]` master switches, `include`/`ignore` glob filters, `max_errors`/`max_warnings` thresholds, and report-only `fail_on = "never"` mode.
- CLI flags: `--config`, `--no-config`, `--disable-rule`, `--enable-rule`, `--max-errors`, `--max-warnings`, `--ignore`, `--include`, `--list-rules`, `--print-default-config`, `--output` (atomic writes), and `--demo` (built-in offline showcase).
- Standalone zero-JS `--format html` report with strict `Content-Security-Policy: default-src 'none'` and full HTML escaping.
- Fine-grained rules: `python/added-conditional-skip` (warning), `rust/added-ignore-with-reason` (warning), `js/added-todo` (warning), `python/broad-except` (warning), and `python/tolerance-loosened` (error).
- Cross-platform release workflow building stripped, thin-LTO binaries (`6.43 MB` on Windows) with `SHA256SUMS.txt`.
- Rigor test suite (`tests/rigor.rs`) including 16-thread parallel byte-determinism verification.

### Fixed

- Allow same-subject expected-value updates (`assert_eq!(add(2, 2), 5)` → `assert_eq!(add(2, 2), 4)` and Python/TS equivalents) without false positives while still catching decoy replacements.
- Deduplicate `it.each` → `it.skip.each` transitions so they emit `js/added-skip` instead of double-reporting `js/deleted-test`.
- Replace randomized `HashMap` ordering with `BTreeMap` and a total finding sort order for guaranteed deterministic parallel output.

## [0.1.0] - 2026-12-26

### Added

- Initial release of `testwash`, a fast, zero-LLM, cross-language test-weakening CI gate built with Rust and `tree-sitter`.
- Unified diff input via file path, stdin, or `--base`/`--head` git revisions.
- **Rust** rules: `rust/deleted-test`, `rust/added-ignore`, `rust/added-allow`, `rust/assertion-weakened`.
- **Python** rules: `python/deleted-test`, `python/added-skip`, `python/added-suppression`, `python/assertion-weakened`.
- **TS/JS** rules: `js/deleted-test`, `js/added-skip`, `js/added-suppression`, `js/assertion-weakened`.
- Output formats: `text`, `json`, and SARIF v2.1.0 (`sarif`).
- Exit codes: `0` (clean), `1` (findings), `2` (error), with `--fail-on warning|error`.
- Composite GitHub Action (`action.yml`) and CI workflow (`.github/workflows/ci.yml`).
