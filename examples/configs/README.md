# Starter `testwash.toml` Configs

Pick the starter closest to your repository and copy it to `./testwash.toml`:

| Project type | File | Default stance |
| --- | --- | --- |
| OSS library or CLI | [`library.toml`](library.toml) | Balanced `standard` profile, fails on warnings |
| Generated SDK / OpenAPI repo | [`sdk-codegen.toml`](sdk-codegen.toml) | Fails on errors, ignores generated stub dirs you list |
| TypeScript / JS web monorepo | [`monorepo-web.toml`](monorepo-web.toml) | Fails on errors; platform guards (`it.runIf`) warn without blocking |
| AI eval / benchmark harness | [`eval-harness.toml`](eval-harness.toml) | `strict` profile + `deep/early-exit-bypass` + `deep/prod-test-env-branch` + `agent/*` |
| Legacy repo (incremental rollout) | [`legacy-ratchet.toml`](legacy-ratchet.toml) | Fails only on *newly introduced* findings via `--baseline` |
| Robotics / simulation / HPC | [`robotics-hpc.toml`](robotics-hpc.toml) | Flags `GTEST_SKIP()`, `DISABLED_`, GPU skips, and `skip_tests` via `[[custom_rules]]` |
| Rust Cargo workspace | [`rust-workspace.toml`](rust-workspace.toml) | `standard` profile tuned for multi-crate Rust repos |
| Bazel multi-language monorepo | [`bazel-monorepo.toml`](bazel-monorepo.toml) | Guards `BUILD`/`BUILD.bazel` `manual` tags, GoogleTest skips, and ignores `bazel-*` outputs |
| Go + gRPC / Bazel service | [`go-grpc-bazel.toml`](go-grpc-bazel.toml) | Strict Go `*_test.go` & Bazel `BUILD` rules; ignores `bazel-*` and generated `*.pb.go` stubs |
| Gemini CLI + Cloud Build repo | [`gemini-cloudbuild.toml`](gemini-cloudbuild.toml) | `strict` profile + opt-in `agent/*` rules for `.gemini/settings.json` & `GEMINI.md` |
| Strict Vitest / TypeScript repo | [`vitest-strict.toml`](vitest-strict.toml) | `strict` profile for `js/*` skips, todos, assertion weakenings, and dead guards |
| Strict Python (pytest + ruff) repo | [`python-strict.toml`](python-strict.toml) | `strict` profile for `python/*` skips, broad excepts, and `# noqa` suppressions |
| Turborepo monorepo | [`turborepo.toml`](turborepo.toml) | `standard` profile ignoring `.turbo/**` and workspace build/coverage outputs |
| C++ / CMake / GoogleTest repo | [`cpp-cmake-gtest.toml`](cpp-cmake-gtest.toml) | Guards `cpp/*` deletions, `GTEST_SKIP()`, `DISABLED_`, and ignores `build/**` |
| Java / Maven / Gradle Spring service | [`java-spring.toml`](java-spring.toml) | Guards JUnit/AssertJ `java/*` rules plus `pom.xml`/Gradle test-skip edits |
| C# / .NET xUnit + FluentAssertions | [`dotnet-xunit.toml`](dotnet-xunit.toml) | Guards `csharp/*` rules including FluentAssertions chain weakenings |
| Kotlin / Android Gradle project | [`kotlin-android-gradle.toml`](kotlin-android-gradle.toml) | Guards `kotlin/*` rules plus Gradle test-task weakening; ignores `build/**` & `.gradle/**` |
| Swift / Xcode / SPM package | [`swift-spm.toml`](swift-spm.toml) | Guards `swift/*` XCTest/Swift Testing rules; ignores `.build/**` & `DerivedData/**` |

```sh
# Example: adopt the eval-harness preset
cp examples/configs/eval-harness.toml testwash.toml
```

Verify any config locally with `testwash --config testwash.toml --list-rules`.
