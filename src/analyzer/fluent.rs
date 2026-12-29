//! Fluent assertion chains: `assertThat(x).isEqualTo(y)` (AssertJ, Truth, AssertK) and
//! `x.Should().Be(y)` (FluentAssertions).

use crate::analyzer::cancel_unchanged;
use crate::model::{Finding, Language, Severity};

/// One assertion chain, read from its subject outwards.
#[derive(Debug, Clone)]
pub struct FluentChain {
    /// The checked expression: `x` in both forms above.
    pub subject: String,
    /// The text up to the first check, which is what a weakened chain keeps.
    pub root: String,
    /// The names of the calls after `root`.
    pub checks: Vec<String>,
    pub norm: String,
    /// The first changed line of the chain, if it has one.
    pub line: Option<usize>,
}

/// Which checks compare with an expected value, and which only say that something is there.
pub struct FluentChecks {
    pub is_exact: fn(&str) -> bool,
    pub is_weak: fn(&str) -> bool,
}

/// Checks on `assertThat(x)` of AssertJ, Truth and AssertK.
pub const ASSERT_THAT: FluentChecks = FluentChecks {
    is_exact: |name| {
        matches!(
            name,
            "isEqualTo"
                | "isEqualByComparingTo"
                | "isSameAs"
                | "isSameInstanceAs"
                | "hasValue"
                | "contains"
                | "containsExactly"
        )
    },
    is_weak: |name| {
        matches!(
            name,
            "isNotNull" | "isPresent" | "isNotEmpty" | "isInstanceOf"
        )
    },
};

/// AssertJ calls that only word the failure message.
pub fn is_description(name: &str) -> bool {
    matches!(
        name,
        "as" | "describedAs" | "withFailMessage" | "overridingErrorMessage"
    )
}

impl FluentChecks {
    /// Build a chain from the text of its start (`assertThat(x)`) and its calls in source order.
    pub fn chain(
        &self,
        subject: String,
        start: String,
        calls: Vec<(String, String)>,
        line: Option<usize>,
    ) -> FluentChain {
        let first_check = calls
            .iter()
            .position(|(name, _)| (self.is_exact)(name) || (self.is_weak)(name))
            .unwrap_or(calls.len());
        let mut root = start;
        for (_, text) in &calls[..first_check] {
            root.push_str(text);
        }
        let mut norm = root.clone();
        for (_, text) in &calls[first_check..] {
            norm.push_str(text);
        }
        FluentChain {
            subject,
            root,
            checks: calls[first_check..]
                .iter()
                .map(|(name, _)| name.clone())
                .collect(),
            norm,
            line,
        }
    }

    fn has_exact(&self, chain: &FluentChain) -> bool {
        chain.checks.iter().any(|c| (self.is_exact)(c))
    }

    fn is_all_weak(&self, chain: &FluentChain) -> bool {
        !chain.checks.is_empty() && chain.checks.iter().all(|c| (self.is_weak)(c))
    }

    /// Report each chain that compared with an expected value and now only says that its subject is
    /// there. `added_equals` holds the other equality assertions the change adds: a subject that one
    /// of them, or an added exact chain, still compares is not weakened.
    pub fn weakened(
        &self,
        removed: Vec<FluentChain>,
        added: Vec<FluentChain>,
        added_equals: &[String],
        rule_id: &str,
        language: Language,
        path: &str,
    ) -> Vec<Finding> {
        let (removed, mut added) = cancel_unchanged(removed, added, |c| c.norm.clone());
        let mut findings = Vec::new();
        for rem in removed.iter().filter(|c| self.has_exact(c)) {
            let still_compared = added
                .iter()
                .filter(|c| self.has_exact(c))
                .map(|c| &c.norm)
                .chain(added_equals)
                .any(|text| mentions(text, &rem.subject));
            if still_compared {
                continue;
            }
            let Some(pos) = added
                .iter()
                .position(|c| c.root == rem.root && self.is_all_weak(c))
            else {
                continue;
            };
            let weak = added.remove(pos);
            let Some(line) = weak.line.or(rem.line) else {
                continue;
            };
            findings.push(Finding {
                rule_id: rule_id.to_string(),
                severity: Severity::Error,
                language,
                file: path.to_string(),
                line,
                message: format!("Assertion weakened from `{}` to `{}`", rem.norm, weak.norm),
                evidence: format!("- {}  + {}", rem.norm, weak.norm),
            });
        }
        findings
    }
}

/// Whether `text` holds `subject` as whole words: `user` in `user.name()`, not in `users`.
fn mentions(text: &str, subject: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(subject).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + subject.len()..].chars().next();
        !(before.is_some_and(is_word) && subject.starts_with(is_word))
            && !(after.is_some_and(is_word) && subject.ends_with(is_word))
    })
}
