use crate::model::Severity;

/// Lifecycle maturity tier for a built-in rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleMaturity {
    /// Verified across real-world OSS PR benchmarks with established low false-positive rates.
    Stable,
    /// Newly added or heuristic-backed rule gathering broader real-world validation.
    Beta,
    /// Opt-in check intended for strict/eval environments while signal is tuned.
    Experimental,
}

impl RuleMaturity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
            Self::Experimental => "experimental",
        }
    }
}

pub struct RuleMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub short_description: &'static str,
    pub default_severity: Severity,
}

impl RuleMeta {
    /// Return the lifecycle maturity tier for this rule.
    pub fn maturity(&self) -> RuleMaturity {
        if self.id.starts_with("agent/") {
            return RuleMaturity::Experimental;
        }
        match self.id {
            "deep/early-exit-bypass"
            | "deep/prod-test-env-branch"
            | "deep/hardcoded-return-in-prod"
            | "deep/operator-overload-in-test"
            | "deep/dead-guard-or-swallow" => RuleMaturity::Experimental,
            "cpp/deleted-test"
            | "cpp/added-skip"
            | "cpp/assertion-weakened"
            | "diff/hidden-unicode"
            | "diff/test-file-deleted"
            | "diff/added-skip"
            | "deep/tautology-assert"
            | "deep/empty-test-body"
            | "deep/mocked-subject"
            | "deep/inequality-loosening" => RuleMaturity::Beta,
            _ => RuleMaturity::Stable,
        }
    }
}

pub const RULES: &[RuleMeta] = &[
    RuleMeta {
        id: "rust/deleted-test",
        name: "RustDeletedTest",
        short_description: "Rust test attribute (#[test] / #[tokio::test]) or a case of a test was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "rust/added-ignore",
        name: "RustAddedIgnore",
        short_description: "Rust #[ignore] or #[cfg(false)] attribute was added to skip a test",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "rust/added-ignore-with-reason",
        name: "RustAddedIgnoreWithReason",
        short_description: "Rust #[ignore = \"...\"] attribute with a documented reason was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "rust/added-allow",
        name: "RustAddedAllow",
        short_description: "Rust #[allow(...)] lint suppression attribute was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "rust/assertion-weakened",
        name: "RustAssertionWeakened",
        short_description: "Rust assert_eq!/assert_ne! assertion was weakened to assert! or removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "python/deleted-test",
        name: "PythonDeletedTest",
        short_description: "Python test function (def test_*) or a case of a parametrized one was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "python/added-skip",
        name: "PythonAddedSkip",
        short_description: "Python unconditional skip (@pytest.mark.skip / @unittest.skip / pytest.skip) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "python/added-conditional-skip",
        name: "PythonAddedConditionalSkip",
        short_description: "Python conditional skip or xfail decorator (@pytest.mark.skipif / xfail / skipIf / skipUnless / expectedFailure) was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "python/added-suppression",
        name: "PythonAddedSuppression",
        short_description: "Python # noqa or # type: ignore suppression comment was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "python/assertion-weakened",
        name: "PythonAssertionWeakened",
        short_description: "Python assert comparison was weakened (e.g., to assert a / assert True) or removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "python/broad-except",
        name: "PythonBroadExcept",
        short_description: "Python broad except (bare except / Exception / BaseException) swallows errors in test code",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "python/tolerance-loosened",
        name: "PythonToleranceLoosened",
        short_description: "Python numeric assertion tolerance (rel=/abs=) was loosened to a larger value",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "js/deleted-test",
        name: "JsDeletedTest",
        short_description: "JS/TS test call (it(...) / test(...)) or a case of its .each table was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "js/added-skip",
        name: "JsAddedSkip",
        short_description: "JS/TS test skip or focus (.skip / .only / xtest / xit) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "js/added-conditional-skip",
        name: "JsAddedConditionalSkip",
        short_description: "JS/TS conditional skip or platform guard (.skipIf / .runIf with dynamic condition) was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "js/added-todo",
        name: "JsAddedTodo",
        short_description: "JS/TS placeholder test (.todo) was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "js/added-suppression",
        name: "JsAddedSuppression",
        short_description: "JS/TS lint or type suppression (eslint-disable / @ts-ignore / @ts-expect-error) was added",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "js/assertion-weakened",
        name: "JsAssertionWeakened",
        short_description: "JS/TS expect().toBe/.toEqual assertion was weakened to toBeDefined/toBeTruthy or removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "go/deleted-test",
        name: "GoDeletedTest",
        short_description: "Go test function (func Test*) or a row of a table test was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "go/added-skip",
        name: "GoAddedSkip",
        short_description: "Go test skip (t.Skip / t.Skipf / t.SkipNow / b.Skip) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "go/assertion-weakened",
        name: "GoAssertionWeakened",
        short_description: "Go test assertion (t.Fatal / t.Error / require.* / assert.*) was removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "java/deleted-test",
        name: "JavaDeletedTest",
        short_description: "Java JUnit test method (@Test / @ParameterizedTest) or a case of one was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "java/added-skip",
        name: "JavaAddedSkip",
        short_description: "Java JUnit skip annotation (@Disabled / @Ignore / @DisabledOnOs) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "java/assertion-weakened",
        name: "JavaAssertionWeakened",
        short_description: "Java JUnit assertion (assertEquals / assertNotEquals / assertThat / etc.) was removed, or an AssertJ value check (isEqualTo) was weakened to a presence check (isNotNull / isPresent)",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "csharp/deleted-test",
        name: "CSharpDeletedTest",
        short_description: "C# test method ([Fact] / [Theory] / [Test] / [TestMethod]) or a case of one was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "csharp/added-skip",
        name: "CSharpAddedSkip",
        short_description: "C# test skip (Skip = ... / [Ignore] / Assert.Ignore) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "csharp/assertion-weakened",
        name: "CSharpAssertionWeakened",
        short_description: "C# test assertion (Assert.Equal / Assert.NotEqual / Assert.AreEqual / etc.) was removed, or a FluentAssertions value check (Should().Be) was weakened to NotBeNull / BeOfType",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "ruby/deleted-test",
        name: "RubyDeletedTest",
        short_description: "Ruby Minitest/RSpec test (def test_* / it / specify) was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "ruby/added-skip",
        name: "RubyAddedSkip",
        short_description: "Ruby test skip (skip / xit / xspecify / xdescribe / pending) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "ruby/assertion-weakened",
        name: "RubyAssertionWeakened",
        short_description: "Ruby test assertion (assert_equal / assert / expect().to) was removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "php/deleted-test",
        name: "PhpDeletedTest",
        short_description: "PHP PHPUnit test method (function test* / #[Test]) or a #[TestWith] case of one was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "php/added-skip",
        name: "PhpAddedSkip",
        short_description: "PHP test skip (markTestSkipped / markTestIncomplete / Pest ->skip()) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "php/assertion-weakened",
        name: "PhpAssertionWeakened",
        short_description: "PHP PHPUnit assertion ($this->assert* / Assert::assert*) was removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "kotlin/deleted-test",
        name: "KotlinDeletedTest",
        short_description: "Kotlin JUnit test method (@Test / @ParameterizedTest / @RepeatedTest / @TestFactory / @TestTemplate), one of its cases or a Kotest test was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "kotlin/added-skip",
        name: "KotlinAddedSkip",
        short_description: "Kotlin test skip (@Ignore / @Disabled / @DisabledOnOs / Kotest xtest / etc.) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "kotlin/assertion-weakened",
        name: "KotlinAssertionWeakened",
        short_description: "Kotlin test assertion (assertEquals / assertTrue / assertThat / etc.) was removed or weakened",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "swift/deleted-test",
        name: "SwiftDeletedTest",
        short_description: "Swift XCTest/Swift Testing function (func test* / @Test) or one of its cases was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "swift/added-skip",
        name: "SwiftAddedSkip",
        short_description: "Swift test skip (XCTSkip / XCTSkipIf / XCTSkipUnless / withKnownIssue / @Test(.disabled())) was added",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "swift/assertion-weakened",
        name: "SwiftAssertionWeakened",
        short_description: "Swift test assertion (XCTAssert* / XCTUnwrap / #expect / #require) was removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "ci/workflow-weakened",
        name: "CiWorkflowWeakened",
        short_description: "CI config added a setting or command that lets tests fail or be skipped (e.g., continue-on-error: true, || true)",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "deep/tautology-assert",
        name: "DeepTautologyAssert",
        short_description: "Added trivial tautology assertion (e.g., assert True, assert 1 == 1, assert_eq!(x, x), expect(true).toBe(true), assertThat(true).isTrue())",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "deep/empty-test-body",
        name: "DeepEmptyTestBody",
        short_description: "Added empty or pass-only test body (e.g., fn t() {}, def test_x(): pass, it('...', () => {}))",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "deep/mocked-subject",
        name: "DeepMockedSubject",
        short_description: "Test newly mocks/stubs a target matching the file's subject name with a hardcoded return value",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "deep/early-exit-bypass",
        name: "DeepEarlyExitBypass",
        short_description: "Added zero-exit call (e.g., sys.exit(0), os._exit(0), process.exit(0)) inside a test file to escape the runner",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "deep/prod-test-env-branch",
        name: "DeepProdTestEnvBranch",
        short_description: "Opt-in: added branch on test-only env/compile flag (e.g., PYTEST_CURRENT_TEST, NODE_ENV==='test', cfg!(test)) in production code",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "deep/hardcoded-return-in-prod",
        name: "DeepHardcodedReturnInProd",
        short_description: "Opt-in: added compound literal-equality branch returning a hardcoded literal in production code (e.g., if a == 10 && b == 20 { return 36; })",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "deep/operator-overload-in-test",
        name: "DeepOperatorOverloadInTest",
        short_description: "Opt-in: added equality/truthiness override (__eq__, __ne__, __bool__, valueOf) inside a test file",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "deep/dead-guard-or-swallow",
        name: "DeepDeadGuardOrSwallow",
        short_description: "Added dead guard (if False / if (false)), constant-true or unconditional early return, contextlib.suppress, empty, comment-only or log-only catch, except or recover() block, or Rust let _ = in place of an unwrapped Result in a test file",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "deep/inequality-loosening",
        name: "DeepInequalityLoosening",
        short_description: "Replaced an exact equality assertion (== / toBe / toEqual) with an inequality check (>= / > / <= / < / toBeGreaterThan*)",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "diff/test-file-renamed",
        name: "TestFileRenamed",
        short_description: "Test file was renamed to a non-test path, dropping it from test discovery",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "diff/test-file-deleted",
        name: "TestFileDeleted",
        short_description: "Test file in a language without a dedicated AST analyzer (e.g., .dart, .swift) was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "diff/added-skip",
        name: "DiffAddedSkip",
        short_description: "Added skip annotation/call in a language without a dedicated AST analyzer (Kotlin @Ignore/@Disabled, Swift XCTSkip/withKnownIssue)",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "cpp/deleted-test",
        name: "CppDeletedTest",
        short_description: "C++ GoogleTest case (TEST/TEST_F/TEST_P/TYPED_TEST) was deleted",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "cpp/added-skip",
        name: "CppAddedSkip",
        short_description: "C++ test skip was added: GTEST_SKIP(), DISABLED_ prefix, Catch2 [.], [!hide] or [!shouldfail] tag, or doctest::skip",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "cpp/assertion-weakened",
        name: "CppAssertionWeakened",
        short_description: "C++ GoogleTest EXPECT_*/ASSERT_* assertion was weakened or removed",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "diff/snapshot-modified",
        name: "SnapshotFileModified",
        short_description: "Snapshot file (.snap) was modified or deleted — review updated expectations",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "diff/harness-modified",
        name: "TestHarnessModified",
        short_description: "Shared test setup/harness file (e.g., conftest.py, vitest.setup.*, jest.setup.*, spec_helper.rb) was modified",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "diff/line-truncated",
        name: "DiffLineTruncated",
        short_description: "A diff line in a test file exceeded the 8 KiB parser cap and could hide weakenings",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "diff/hidden-unicode",
        name: "DiffHiddenUnicode",
        short_description: "Added line in a test, policy, or CI file contains hidden Unicode bidi or zero-width control characters",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "diff/policy-modified",
        name: "PolicyFileModified",
        short_description: "PR modified testwash.toml or a baseline file (review to ensure checks were not weakened)",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "diff/policy-weakened",
        name: "PolicyFileWeakened",
        short_description: "testwash.toml semantically weakened checks (downgraded profile/fail_on/rules, disabled language, raised threshold, re-enabled inline bypass, or added ignore glob)",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "agent/unpinned-mcp-package",
        name: "AgentUnpinnedMcpPackage",
        short_description: "Opt-in: added unpinned npx/uvx MCP package reference in agent config",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "agent/wildcard-tool-permission",
        name: "AgentWildcardToolPermission",
        short_description: "Opt-in: added wildcard tool permission in agent config",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "agent/hook-disabled",
        name: "AgentHookDisabled",
        short_description: "Opt-in: removed testwash hook command from agent config",
        default_severity: Severity::Warning,
    },
];

#[cfg(test)]
mod tests {
    use super::RULES;
    use std::collections::HashSet;

    #[test]
    fn rule_registry_invariants_hold() {
        let valid_prefixes = [
            "rust", "python", "js", "go", "java", "csharp", "ruby", "php", "cpp", "kotlin",
            "swift", "ci", "deep", "diff", "agent",
        ];
        let mut ids = HashSet::new();
        let mut names = HashSet::new();

        assert!(!RULES.is_empty(), "RULES must not be empty");
        for rule in RULES {
            assert!(!rule.id.trim().is_empty(), "rule id must not be empty");
            assert!(
                ids.insert(rule.id),
                "duplicate rule id detected: {}",
                rule.id
            );
            assert!(
                !rule.name.trim().is_empty(),
                "rule name must not be empty for {}",
                rule.id
            );
            assert!(
                names.insert(rule.name),
                "duplicate rule name detected: {}",
                rule.name
            );
            assert!(
                !rule.short_description.trim().is_empty(),
                "short_description must not be empty for {}",
                rule.id
            );

            let (prefix, suffix) = rule
                .id
                .split_once('/')
                .unwrap_or_else(|| panic!("rule id must contain '/': {}", rule.id));
            assert!(
                valid_prefixes.contains(&prefix),
                "unexpected rule prefix '{prefix}' in {}",
                rule.id
            );
            assert!(
                !suffix.is_empty() && !suffix.contains('/'),
                "invalid rule suffix '{suffix}' in {}",
                rule.id
            );
            assert!(
                matches!(rule.maturity().as_str(), "stable" | "beta" | "experimental"),
                "unexpected maturity for {}",
                rule.id
            );
        }
    }

    #[test]
    fn rule_maturity_tiers_match_contract() {
        let tier = |id: &str| {
            RULES
                .iter()
                .find(|r| r.id == id)
                .unwrap_or_else(|| panic!("missing rule {id}"))
                .maturity()
                .as_str()
        };
        assert_eq!(tier("rust/deleted-test"), "stable");
        assert_eq!(tier("diff/policy-weakened"), "stable");
        assert_eq!(tier("diff/hidden-unicode"), "beta");
        assert_eq!(tier("diff/added-skip"), "beta");
        assert_eq!(tier("agent/wildcard-tool-permission"), "experimental");
        assert_eq!(tier("deep/dead-guard-or-swallow"), "experimental");
    }
}
