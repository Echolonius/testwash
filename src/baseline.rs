use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::analyzer::normalize_ws;
use crate::model::Finding;

pub const BASELINE_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BaselineEntry {
    pub rule_id: String,
    pub file: String,
    pub evidence: String,
}

impl BaselineEntry {
    /// Build a line-number-independent key from a finding.
    pub fn from_finding(f: &Finding) -> Self {
        let file = f.file.replace('\\', "/");
        let file = file.strip_prefix("./").unwrap_or(&file).to_string();
        Self {
            rule_id: f.rule_id.clone(),
            file,
            evidence: normalize_ws(&f.evidence),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline {
    pub version: u32,
    pub entries: Vec<BaselineEntry>,
}

impl Baseline {
    /// Build a deterministically sorted baseline from the given findings.
    pub fn from_findings(findings: &[Finding]) -> Self {
        let mut entries: Vec<BaselineEntry> =
            findings.iter().map(BaselineEntry::from_finding).collect();
        entries.sort();
        Self {
            version: BASELINE_FORMAT_VERSION,
            entries,
        }
    }

    /// Load and validate a baseline JSON file from disk.
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("failed to read baseline file `{}`", path.display()))?;
        let baseline: Self = serde_json::from_str(&content)
            .with_context(|| format!("failed to parse baseline file `{}`", path.display()))?;
        if baseline.version != BASELINE_FORMAT_VERSION {
            bail!(
                "unsupported baseline version {} in `{}` (expected {})",
                baseline.version,
                path.display(),
                BASELINE_FORMAT_VERSION
            );
        }
        Ok(baseline)
    }

    /// Serialize to deterministic, pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String> {
        let mut sorted = self.clone();
        sorted.entries.sort();
        let mut out = serde_json::to_string_pretty(&sorted)?;
        out.push('\n');
        Ok(out)
    }

    /// Partition findings into `(active_findings, baselined_count)` using multiset matching
    /// so duplicate identical findings beyond the baselined count are still reported.
    pub fn filter_findings(&self, findings: Vec<Finding>) -> (Vec<Finding>, usize) {
        let mut remaining: BTreeMap<BaselineEntry, usize> = BTreeMap::new();
        for entry in &self.entries {
            *remaining.entry(entry.clone()).or_insert(0) += 1;
        }

        let mut active = Vec::with_capacity(findings.len());
        let mut baselined = 0usize;
        for f in findings {
            let key = BaselineEntry::from_finding(&f);
            if let Some(count) = remaining.get_mut(&key) {
                if *count > 0 {
                    *count -= 1;
                    baselined += 1;
                    continue;
                }
            }
            active.push(f);
        }
        (active, baselined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Language, Severity};

    fn make_finding(rule_id: &str, file: &str, line: usize, evidence: &str) -> Finding {
        Finding {
            rule_id: rule_id.to_string(),
            severity: Severity::Error,
            language: Language::Rust,
            file: file.to_string(),
            line,
            message: "msg".to_string(),
            evidence: evidence.to_string(),
        }
    }

    #[test]
    fn baseline_matches_moved_lines_and_normalizes_paths_and_whitespace() {
        let base_findings = vec![make_finding(
            "rust/added-ignore",
            r".\tests\auth.rs",
            10,
            "#[ignore]   fn  old_test()",
        )];
        let baseline = Baseline::from_findings(&base_findings);
        let moved = vec![make_finding(
            "rust/added-ignore",
            "tests/auth.rs",
            42,
            "#[ignore] fn old_test()",
        )];
        let (active, baselined) = baseline.filter_findings(moved);
        assert!(
            active.is_empty(),
            "expected moved finding to match baseline"
        );
        assert_eq!(baselined, 1);
    }

    #[test]
    fn baseline_uses_multiset_matching_for_duplicates() {
        let f = make_finding("rust/added-ignore", "tests/a.rs", 1, "#[ignore]");
        let baseline = Baseline::from_findings(std::slice::from_ref(&f));
        let (active, baselined) = baseline.filter_findings(vec![
            f.clone(),
            make_finding("rust/added-ignore", "tests/a.rs", 20, "#[ignore]"),
        ]);
        assert_eq!(baselined, 1);
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].line, 20);
    }

    #[test]
    fn baseline_roundtrips_json_deterministically_and_rejects_bad_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baseline.json");
        let findings = vec![
            make_finding("b/rule", "b.rs", 2, "e2"),
            make_finding("a/rule", "a.rs", 1, "e1"),
        ];
        let baseline = Baseline::from_findings(&findings);
        let json = baseline.to_json_pretty().unwrap();
        fs::write(&path, &json).unwrap();
        let loaded = Baseline::from_file(&path).unwrap();
        assert_eq!(loaded, baseline);
        assert_eq!(loaded.entries[0].rule_id, "a/rule");

        fs::write(&path, r#"{"version": 99, "entries": []}"#).unwrap();
        let err = Baseline::from_file(&path).unwrap_err().to_string();
        assert!(err.contains("unsupported baseline version 99"), "{err}");
    }
}
