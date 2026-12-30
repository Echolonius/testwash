# testwash Project Status & Handoff Log

Last updated: **2026-12-29**

This file is the single source of truth for any new conversation, collaborator, or fresh agent session picking up `Echolonius/testwash`. See [`docs/OPERATIONS.md`](OPERATIONS.md) for the maintenance playbook and release checklist.

## Snapshot

- **Latest tag:** `v0.25.0` (64 rules including full Kotlin & Swift AST analyzers, `ci/workflow-weakened` across 10+ CI/build systems, fluent AssertJ/FluentAssertions weakening, parameterized case-loss tracking, `--format junit`, `--format gitlab-codequality`, `--format github-annotations`, `--format ndjson`, `--summary-only`, deterministic `remediation` hints in hook & MCP outputs, and live 30-PR Google/OSS audit)
- **Languages (11 + CI/build configs):** Rust, Python, TypeScript/JavaScript, Go, Java, C#/.NET, Ruby, PHP, C++, Kotlin, Swift, GitHub Actions, GitLab CI, CircleCI, Buildkite, Azure Pipelines, Jenkinsfile, Bitbucket, Drone, Travis, Woodpecker, AppVeyor, Semaphore, TeamCity, Bazel, Maven, Gradle, Make, just, Task, `nextest`
- **Rules:** 64 toggleable rules across `fast` / `standard` / `strict` profiles (+ opt-in `agent/*`, `deep/early-exit-bypass`, `deep/dead-guard-or-swallow`, `deep/prod-test-env-branch`, `deep/hardcoded-return-in-prod`, `deep/operator-overload-in-test`)
- **Local tests:** 337/337 Rust (231 unit + 24 config + 35 integration + 47 rigor) + 4/4 regression fixtures passing, `clippy -D warnings` clean, `fmt` clean
- **GitHub repo settings:** Discussions enabled (`has_discussions: true`), high-intent AI-agent & CI discovery topics set
- **GitHub traction (as of 2026-12-29):** 1 total star, **18 forks**, 0 watchers, **38 open issues**

## Distribution Readiness

- **crates.io:** live (`cargo install testwash`)
- **GitHub Releases:** 4 targets (`linux-x86_64`, `linux-aarch64`, `macos-arm64`, `windows-x86_64`) + `SHA256SUMS.txt` + Sigstore build provenance attestations
- **Install scripts:** `scripts/install.sh`, `scripts/install.ps1`
- **Docker / OCI:** [`Dockerfile`](../Dockerfile) + `.dockerignore` (minimal distroless, non-root)
- **Homebrew:** [`Formula/testwash.rb`](../Formula/testwash.rb) (checksums synced to published `v0.25.0` `SHA256SUMS.txt`)
- **npm wrapper:** [`wrappers/npm/`](../wrappers/npm/) (source wrapper present; automated npmjs publishing intentionally not used per [`TRANSPARENCY.md`](../TRANSPARENCY.md))
- **PyPI wrapper:** [`wrappers/pypi/`](../wrappers/pypi/) (source wrapper present; automated PyPI publishing intentionally not used per [`TRANSPARENCY.md`](../TRANSPARENCY.md))
- **Pre-commit & GitHub Action:** `.pre-commit-hooks.yaml`, `action.yml`

## Verified Audit History (Real Merged OSS PRs)

Total real merged OSS PRs audited across sessions: **121+** across 24 major repos.

| Version | Repos audited | Result (`--fail-on error`) | Notes |
| --- | --- | --- | --- |
| `v0.13.0` | `clap-rs/clap` (5), `pytest-dev/pytest` (5), `vitest-dev/vitest` (5), `cli/cli` (6), `gin-gonic/gin` (6) | 25/26 clean PRs clean; `cli#15428` real weakening caught; `gin#5015` refactor flag | Pinned in `benchmarks/manifest.json` |
| `v0.14.0` | `junit-team/junit5` (5), `spring-projects/spring-boot` (5), `dotnet/runtime` (7), `xunit/xunit` (8) | 24/25 clean; `xunit#3598` reduced `149` -> `50` findings after `v0.14.1` fix | Caught C# skip-edit FP & deleted-file assertion noise |
| `v0.14.1` | `google/guava` (5), `junit-team/junit5` (5), `dotnet/aspnetcore` (5), `dotnet/runtime` (4), `tokio-rs/tokio` (5), `django/django` (5) | 28/29 clean; `guava#9061` conservative refactor flag | `django#22462` uses dynamic `django_test_skips` dict (documented limitation); 19 Java/C# PRs pinned in manifest |
| `v0.15.0` | `rails/rails` (5), `rspec/rspec-core` (5), `laravel/framework` (5), `symfony/symfony` (5) | 19/20 clean; `rspec-core#3114` genuinely caught (*"Relax constraint for Ruby 3.4.0"*) | **0 false positives** on first run of Ruby & PHP analyzers |
| `v0.16.0` | `rubocop/rubocop` (10), `sebastianbergmann/phpunit` (4), `laravel/framework` (6) | 19/20 clean; `laravel/framework#63076` genuinely caught (`$this->markTestSkipped`) | **0 false positives**; all 20 pinned at the time (80 total in `v0.16.0`) |
| `v0.21.0` | `google/googletest` (5), `abseil/abseil-cpp` (5), `bazelbuild/bazel` (5) | 14/15 clean; `bazel#34066` accurately surfaced intentional deletion of `testSymlinkCreationFailsForDirectory` | **0 false positives** (incl. 254-file `abseil-cpp#2848`); C++ AST (`tree-sitter-cpp`, `beta`) re-verified clean on `googletest#5238` & `abseil#2848` |
| `v0.21.0` | `openai/codex` (5), `openai/openai-python` (5), `openai/tiktoken` (5) | 15/15 clean after `rust.rs` fix (`codex#71239` paired nearest-line `assert!(matches!(... if actual == &response))`) | **0 false positives**; all 5 recent `openai-python` PRs were dep bumps; `codex#71239` (44 files) clean |
| `v0.21.0` *(main)* | `google/protobuf` (5), `grpc/grpc` (5), `envoyproxy/envoy` (5) | 13/15 clean (`envoy` 5/5, `protobuf` 4/5, `grpc` 4/5) | `protobuf#32485` migrated `TEST` → `PB_TEST` macro; `cpp/*` remains `beta` while gathering broader C++ signal |

**Adversarial suite (`benchmarks/manifest.json`):** 39/39 checked-in patches caught (**105 total manifest entries**: 39 adversarial + 66 real merged OSS PRs across Rust, Python, TS/JS, Go, Java, C#, Ruby, PHP, Dart, CI, runner configs, harnesses, and policy).

## Curated Directory Eligibility Notes

- **`github/awesome-copilot`:** [`github/awesome-copilot#7544`](https://github.com/github/awesome-copilot/pull/7544) — **CLOSED (2026-12-29)** (maintainer noted Copilot does not process `sessionEnd` hook output and `testwash` already documents its own Copilot integration).
- **`myugan/awesome-cicd-security`:** PR opened — [`myugan/awesome-cicd-security#87`](https://github.com/myugan/awesome-cicd-security/pull/87) (adds `testwash` under **Tools**).
- **`hesreallyhim/awesome-claude-code`** (checked 2026-12-26): requires **>= 14 days old** (eligible **2027-01-09**) or **>= 100 stars**, submitted via the web UI issue form. **Do not submit before 2027-01-09.**
- **`punkpeye/awesome-mcp-servers`** (checked 2026-12-26): requires a backlink to a `glama.ai/mcp/servers` listing.
- **`analysis-tools-dev/static-analysis`** (checked 2026-12-26): requires **6 months public age**, **>= 20 GitHub stars**, and **> 1 human contributor** (bots excluded). **Do not submit yet** — their CI bot auto-closes ineligible PRs.

## Prioritized Next Steps

1. **`v0.25.0` release & Homebrew sync** — **done** (`Formula/testwash.rb` synced to `v0.25.0` checksums; CI, macOS CI, and OpenSSF Scorecard green).
2. **Code organization & starter presets** — **done** (`src/analyzer/deep.rs` extracted from `src/lib.rs`, 5 validated configs in `examples/configs/`, `diff/harness-modified` rule added).
3. Wait for maintainer review on [`myugan/awesome-cicd-security#87`](https://github.com/myugan/awesome-cicd-security/pull/87).
4. Submit to `hesreallyhim/awesome-claude-code` on or after **2027-01-09** (via web UI issue form).
5. Track open issue [`#30`](https://github.com/Echolonius/testwash/issues/30) and RFCs [`#286`](https://github.com/Echolonius/testwash/issues/286)–[`#295`](https://github.com/Echolonius/testwash/issues/295).
