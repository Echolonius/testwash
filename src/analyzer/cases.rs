//! Cases of parameterized tests: `[InlineData(1)]`, `@ValueSource(ints = {1, 2})`, `#[case(1)]`.

use std::collections::{BTreeMap, HashSet};

use crate::analyzer::cancel_unchanged;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseKind {
    /// One case, written out in the attribute.
    Case,
    /// A test without parameters, which takes the place of one case when it is added.
    PlainTest,
    /// Cases kept elsewhere (`[MemberData]`, `@MethodSource`), any number of them.
    Source,
}

#[derive(Debug, Clone)]
pub struct Case {
    pub kind: CaseKind,
    pub method: String,
    pub text: String,
    pub line: usize,
}

/// Changed cases of one side of a file, and the methods that its hunks show.
#[derive(Default)]
pub struct Cases {
    pub changed: Vec<Case>,
    pub methods: HashSet<String>,
}

impl Cases {
    /// First lost case and number of lost cases of each method that stays with fewer cases.
    /// An edited case and a list that moves to a data source lose nothing.
    pub fn lost(self, added: Cases) -> Vec<(Case, usize)> {
        let methods = added.methods;
        let (removed, added) = cancel_unchanged(self.changed, added.changed, |c| {
            (c.method.clone(), c.text.clone())
        });
        let mut lost: BTreeMap<String, Vec<Case>> = BTreeMap::new();
        for case in removed {
            if case.kind == CaseKind::Case && methods.contains(&case.method) {
                lost.entry(case.method.clone()).or_default().push(case);
            }
        }
        for case in added {
            if let Some(cases) = lost.get_mut(&case.method) {
                if case.kind == CaseKind::Source {
                    cases.clear();
                } else {
                    cases.pop();
                }
            }
        }
        lost.into_values()
            .filter_map(|cases| {
                let count = cases.len();
                cases.into_iter().next().map(|first| (first, count))
            })
            .collect()
    }
}
