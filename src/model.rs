use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Tsx,
    Go,
    Java,
    CSharp,
    Ruby,
    Php,
    Cpp,
    Kotlin,
    Swift,
    Yaml,
}

impl Language {
    pub fn from_path(path: &str) -> Option<Self> {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".rs") {
            Some(Self::Rust)
        } else if lower.ends_with(".go") {
            Some(Self::Go)
        } else if lower.ends_with(".java") {
            Some(Self::Java)
        } else if lower.ends_with(".cs") {
            Some(Self::CSharp)
        } else if lower.ends_with(".rb") {
            Some(Self::Ruby)
        } else if lower.ends_with(".php") {
            Some(Self::Php)
        } else if lower.ends_with(".cc") || lower.ends_with(".cpp") || lower.ends_with(".cxx") {
            Some(Self::Cpp)
        } else if lower.ends_with(".kt") || lower.ends_with(".kts") {
            Some(Self::Kotlin)
        } else if lower.ends_with(".swift") {
            Some(Self::Swift)
        } else if lower.ends_with(".yml") || lower.ends_with(".yaml") {
            Some(Self::Yaml)
        } else if lower.ends_with(".py") || lower.ends_with(".pyi") {
            Some(Self::Python)
        } else if lower.ends_with(".tsx") {
            Some(Self::Tsx)
        } else if lower.ends_with(".ts") || lower.ends_with(".mts") || lower.ends_with(".cts") {
            Some(Self::TypeScript)
        } else if lower.ends_with(".js")
            || lower.ends_with(".jsx")
            || lower.ends_with(".mjs")
            || lower.ends_with(".cjs")
        {
            Some(Self::JavaScript)
        } else {
            None
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Tsx => "tsx",
            Self::Go => "go",
            Self::Java => "java",
            Self::CSharp => "csharp",
            Self::Ruby => "ruby",
            Self::Php => "php",
            Self::Cpp => "cpp",
            Self::Kotlin => "kotlin",
            Self::Swift => "swift",
            Self::Yaml => "yaml",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn sarif_level(&self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    pub language: Language,
    pub file: String,
    pub line: usize,
    pub message: String,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub files_scanned: usize,
    pub total: usize,
    pub errors: usize,
    pub warnings: usize,
    #[serde(default)]
    pub suppressed: usize,
    #[serde(default)]
    pub baselined: usize,
}

impl Summary {
    pub fn from_findings(findings: &[Finding], files_scanned: usize) -> Self {
        Self::from_findings_with_counts(findings, files_scanned, 0, 0)
    }

    pub fn from_findings_with_suppressed(
        findings: &[Finding],
        files_scanned: usize,
        suppressed: usize,
    ) -> Self {
        Self::from_findings_with_counts(findings, files_scanned, suppressed, 0)
    }

    pub fn from_findings_with_counts(
        findings: &[Finding],
        files_scanned: usize,
        suppressed: usize,
        baselined: usize,
    ) -> Self {
        let mut errors = 0;
        let mut warnings = 0;
        for f in findings {
            match f.severity {
                Severity::Error => errors += 1,
                Severity::Warning => warnings += 1,
            }
        }
        Self {
            files_scanned,
            total: findings.len(),
            errors,
            warnings,
            suppressed,
            baselined,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub version: String,
    pub summary: Summary,
    pub findings: Vec<Finding>,
}
