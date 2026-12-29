use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::model::{Language, Severity};
use crate::rules::RULES;

pub const DEFAULT_CONFIG_FILENAME: &str = "testwash.toml";
const MAX_GLOB_PATTERN_LEN: usize = 512;

pub const DEFAULT_CONFIG_TEMPLATE: &str = r#"# testwash configuration (all fields are optional — delete this file anytime to use defaults)

# Scan depth profile: "fast", "standard" (default), or "strict"
# - fast: hard blockers only (deleted tests, hard skips, CI weakening, renames)
# - standard: full default ruleset
# - strict: promotes documented skips/warnings to errors, enables deep/tautology-assert,
#   and disables inline testwash:allow bypasses unless explicitly enabled below
profile = "standard"

# Allow inline `// testwash:allow` / `# testwash:allow` comments to suppress a finding
# Set to false to disallow inline bypasses completely. (Defaults to false under "strict".)
# allow_inline_comments = true

# Optional baseline file for ratchet mode (only fail on newly introduced findings)
# Generate with: testwash --write-baseline .testwash-baseline.json
# baseline = ".testwash-baseline.json"

# When should testwash exit with code 1?
# Options: "warning" (default), "error", or "never" (report-only mode)
fail_on = "warning"

# Optional numeric thresholds (overrides default fail_on when set)
# max_errors = 0
# max_warnings = 5

# Optional path filters (supports *, **, and ? globs; forward slashes)
# If `include` is non-empty, only matching files are scanned.
# `ignore` always wins over `include`.
include = []
ignore = [
  # "examples/**",
  # "legacy/**",
]

# Quick master switches per language
[languages]
rust = true
python = true
js = true
go = true
java = true
csharp = true
ruby = true
php = true
cpp = true

# Per-rule overrides: "error", "warn" (or "warning"), or "off"
# Supports wildcards like "python/*" = "off" or exact IDs like "rust/added-allow" = "off".
# Exact rule IDs always win over wildcards and language switches.
[rules]
# "rust/added-allow" = "off"
# "python/added-suppression" = "off"
# "js/added-suppression" = "off"
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleMode {
    Off,
    #[serde(alias = "warn")]
    Warning,
    Error,
}

impl RuleMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn to_severity(self) -> Option<Severity> {
        match self {
            Self::Off => None,
            Self::Warning => Some(Severity::Warning),
            Self::Error => Some(Severity::Error),
        }
    }

    pub fn from_severity(severity: Severity) -> Self {
        match severity {
            Severity::Warning => Self::Warning,
            Severity::Error => Self::Error,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailOn {
    #[default]
    #[serde(alias = "warn")]
    Warning,
    Error,
    #[serde(alias = "none")]
    Never,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageConfig {
    pub rust: Option<bool>,
    pub python: Option<bool>,
    pub js: Option<bool>,
    pub go: Option<bool>,
    pub java: Option<bool>,
    pub csharp: Option<bool>,
    pub ruby: Option<bool>,
    pub php: Option<bool>,
    pub cpp: Option<bool>,
    pub kotlin: Option<bool>,
    pub swift: Option<bool>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Fast,
    #[default]
    Standard,
    Strict,
}

impl Profile {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Standard => "standard",
            Self::Strict => "strict",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomRule {
    pub id: String,
    pub pattern: String,
    pub severity: Option<RuleMode>,
    pub paths: Option<Vec<String>>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub profile: Option<Profile>,
    pub fail_on: Option<FailOn>,
    pub max_errors: Option<usize>,
    pub max_warnings: Option<usize>,
    pub allow_inline_comments: Option<bool>,
    pub baseline: Option<String>,
    pub include: Vec<String>,
    pub ignore: Vec<String>,
    pub languages: LanguageConfig,
    pub rules: BTreeMap<String, RuleMode>,
    pub custom_rules: Vec<CustomRule>,
}

impl Config {
    /// Load a TOML config file from disk and validate rule IDs/wildcards.
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("failed to read config file `{}`", path.display()))?;
        let cfg = Self::from_toml_str(&content)
            .with_context(|| format!("failed to parse config file `{}`", path.display()))?;
        Ok(cfg)
    }

    /// Parse and validate a TOML config string.
    pub fn from_toml_str(content: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(content)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Discover `testwash.toml` in the current directory if present, otherwise return defaults.
    pub fn load_default() -> Result<Self> {
        let path = Path::new(DEFAULT_CONFIG_FILENAME);
        if path.is_file() {
            Self::from_file(path)
        } else {
            Ok(Self::default())
        }
    }

    /// Validate configured rule keys and glob bounds so typos or oversized patterns fail loudly.
    pub fn validate(&self) -> Result<()> {
        for key in self.rules.keys() {
            if !is_valid_rule_selector(key) {
                bail!(
                    "unknown rule `{key}` in config (run `testwash --list-rules` to see valid IDs)"
                );
            }
        }
        for pat in self.include.iter().chain(self.ignore.iter()) {
            if pat.len() > MAX_GLOB_PATTERN_LEN {
                bail!("glob pattern exceeds maximum length of {MAX_GLOB_PATTERN_LEN} characters");
            }
        }
        let mut seen_custom_ids = BTreeSet::new();
        for rule in &self.custom_rules {
            if rule.id.trim().is_empty() {
                bail!("custom rule `id` must not be empty");
            }
            if rule.pattern.trim().is_empty() {
                bail!("custom rule `{}` pattern must not be empty", rule.id);
            }
            if !seen_custom_ids.insert(rule.id.as_str()) {
                bail!("duplicate custom rule id `{}` in config", rule.id);
            }
            if let Some(paths) = &rule.paths {
                for pat in paths {
                    if pat.len() > MAX_GLOB_PATTERN_LEN {
                        bail!(
                            "glob pattern exceeds maximum length of {MAX_GLOB_PATTERN_LEN} characters"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Active scan depth profile (defaults to `Standard`).
    pub fn active_profile(&self) -> Profile {
        self.profile.unwrap_or_default()
    }

    /// Whether inline `testwash:allow` comments are honored (defaults to `true`, or `false` under `strict`).
    pub fn allows_inline_comments(&self) -> bool {
        self.allow_inline_comments
            .unwrap_or(self.active_profile() != Profile::Strict)
    }

    /// Check whether a file path should be scanned given `include` and `ignore` globs.
    pub fn should_scan_path(&self, path: &str) -> bool {
        let norm = normalize_path(path);
        if self.ignore.iter().any(|pat| glob_match(pat, &norm)) {
            return false;
        }
        if !self.include.is_empty() && !self.include.iter().any(|pat| glob_match(pat, &norm)) {
            return false;
        }
        true
    }

    /// Check whether a language is enabled by `[languages]`.
    pub fn is_language_enabled(&self, language: Language) -> bool {
        match language {
            Language::Rust => self.languages.rust.unwrap_or(true),
            Language::Python => self.languages.python.unwrap_or(true),
            Language::JavaScript | Language::TypeScript | Language::Tsx => {
                self.languages.js.unwrap_or(true)
            }
            Language::Go => self.languages.go.unwrap_or(true),
            Language::Java => self.languages.java.unwrap_or(true),
            Language::CSharp => self.languages.csharp.unwrap_or(true),
            Language::Ruby => self.languages.ruby.unwrap_or(true),
            Language::Php => self.languages.php.unwrap_or(true),
            Language::Cpp => self.languages.cpp.unwrap_or(true),
            Language::Kotlin => self.languages.kotlin.unwrap_or(true),
            Language::Swift => self.languages.swift.unwrap_or(true),
            Language::Yaml => true,
        }
    }

    /// Resolve the effective mode for a rule ID and its default severity.
    ///
    /// Precedence:
    /// 1. Exact rule ID in `[rules]`
    /// 2. Language toggle in `[languages]` (if explicitly set to `false`)
    /// 3. Language wildcard in `[rules]` (e.g. `"python/*"`)
    /// 4. Global wildcard `"*"` in `[rules]`
    /// 5. Built-in default severity
    pub fn effective_rule_mode(&self, rule_id: &str, default_severity: Severity) -> RuleMode {
        if let Some(&mode) = self.rules.get(rule_id) {
            return mode;
        }

        if let Some((prefix, _)) = rule_id.split_once('/') {
            let lang_disabled = match prefix {
                "rust" => self.languages.rust == Some(false),
                "python" => self.languages.python == Some(false),
                "js" => self.languages.js == Some(false),
                "go" => self.languages.go == Some(false),
                "java" => self.languages.java == Some(false),
                "csharp" => self.languages.csharp == Some(false),
                "ruby" => self.languages.ruby == Some(false),
                "php" => self.languages.php == Some(false),
                "cpp" => self.languages.cpp == Some(false),
                "kotlin" => self.languages.kotlin == Some(false),
                "swift" => self.languages.swift == Some(false),
                _ => false,
            };
            if lang_disabled {
                return RuleMode::Off;
            }

            let wildcard = format!("{prefix}/*");
            if let Some(&mode) = self.rules.get(&wildcard) {
                return mode;
            }
        }

        if let Some(&mode) = self.rules.get("*") {
            return mode;
        }

        if rule_id.starts_with("agent/") {
            return RuleMode::Off;
        }

        if self.custom_rules.iter().any(|r| r.id == rule_id) {
            return RuleMode::from_severity(default_severity);
        }

        match self.active_profile() {
            Profile::Fast => {
                if matches!(
                    rule_id,
                    "rust/deleted-test"
                        | "rust/added-ignore"
                        | "python/deleted-test"
                        | "python/added-skip"
                        | "js/deleted-test"
                        | "js/added-skip"
                        | "go/deleted-test"
                        | "go/added-skip"
                        | "java/deleted-test"
                        | "java/added-skip"
                        | "csharp/deleted-test"
                        | "csharp/added-skip"
                        | "ruby/deleted-test"
                        | "ruby/added-skip"
                        | "php/deleted-test"
                        | "php/added-skip"
                        | "cpp/deleted-test"
                        | "cpp/added-skip"
                        | "kotlin/deleted-test"
                        | "kotlin/added-skip"
                        | "swift/deleted-test"
                        | "swift/added-skip"
                        | "ci/workflow-weakened"
                        | "diff/test-file-renamed"
                ) {
                    RuleMode::from_severity(default_severity)
                } else {
                    RuleMode::Off
                }
            }
            Profile::Standard => {
                if matches!(
                    rule_id,
                    "deep/tautology-assert"
                        | "deep/empty-test-body"
                        | "deep/mocked-subject"
                        | "deep/early-exit-bypass"
                        | "deep/prod-test-env-branch"
                        | "deep/hardcoded-return-in-prod"
                        | "deep/operator-overload-in-test"
                        | "deep/dead-guard-or-swallow"
                ) {
                    RuleMode::Off
                } else {
                    RuleMode::from_severity(default_severity)
                }
            }
            Profile::Strict => {
                if matches!(
                    rule_id,
                    "rust/added-ignore-with-reason"
                        | "python/added-conditional-skip"
                        | "js/added-conditional-skip"
                        | "js/added-todo"
                        | "python/broad-except"
                        | "ci/workflow-weakened"
                        | "deep/tautology-assert"
                        | "deep/empty-test-body"
                        | "deep/early-exit-bypass"
                        | "deep/dead-guard-or-swallow"
                        | "diff/added-skip"
                        | "diff/harness-modified"
                ) {
                    RuleMode::Error
                } else {
                    RuleMode::from_severity(default_severity)
                }
            }
        }
    }

    /// Determine whether a report summary should cause exit code `1`.
    pub fn should_fail(&self, errors: usize, warnings: usize) -> bool {
        let fail_on = self.fail_on.unwrap_or_default();
        if fail_on == FailOn::Never {
            return false;
        }

        if let Some(max_e) = self.max_errors {
            if errors > max_e {
                return true;
            }
        } else if errors > 0 {
            return true;
        }

        if let Some(max_w) = self.max_warnings {
            if warnings > max_w {
                return true;
            }
        } else if fail_on == FailOn::Warning && warnings > 0 {
            return true;
        }

        false
    }

    /// Enforce that `self` (the effective repo/CLI config) only tightens — never weakens —
    /// an immutable organization/base policy `base`.
    ///
    /// Returns an error listing every detected weakening so CI fails closed (exit 2).
    pub fn enforce_monotonic_base(&self, base: &Config) -> Result<()> {
        let mut violations = Vec::new();

        let profile_rank = |p: Profile| match p {
            Profile::Fast => 0u8,
            Profile::Standard => 1,
            Profile::Strict => 2,
        };
        if profile_rank(self.active_profile()) < profile_rank(base.active_profile()) {
            violations.push(format!(
                "profile weakened from `{}` to `{}`",
                base.active_profile().as_str(),
                self.active_profile().as_str()
            ));
        }

        let fail_on_rank = |f: FailOn| match f {
            FailOn::Never => 0u8,
            FailOn::Error => 1,
            FailOn::Warning => 2,
        };
        let base_fail_on = base.fail_on.unwrap_or_default();
        let self_fail_on = self.fail_on.unwrap_or_default();
        if fail_on_rank(self_fail_on) < fail_on_rank(base_fail_on) {
            violations.push(format!(
                "fail_on weakened from `{base_fail_on:?}` to `{self_fail_on:?}`"
            ));
        }

        if !base.allows_inline_comments() && self.allows_inline_comments() {
            violations.push("allow_inline_comments weakened from `false` to `true`".to_string());
        }

        if let Some(base_max_e) = base.max_errors {
            match self.max_errors {
                None => violations.push(format!(
                    "max_errors removed (base requires <= {base_max_e})"
                )),
                Some(self_max_e) if self_max_e > base_max_e => violations.push(format!(
                    "max_errors raised from {base_max_e} to {self_max_e}"
                )),
                _ => {}
            }
        }

        if let Some(base_max_w) = base.max_warnings {
            match self.max_warnings {
                None => violations.push(format!(
                    "max_warnings removed (base requires <= {base_max_w})"
                )),
                Some(self_max_w) if self_max_w > base_max_w => violations.push(format!(
                    "max_warnings raised from {base_max_w} to {self_max_w}"
                )),
                _ => {}
            }
        }

        let base_ignores: BTreeSet<&str> = base.ignore.iter().map(String::as_str).collect();
        for pat in &self.ignore {
            if !base_ignores.contains(pat.as_str()) {
                violations.push(format!("added ignore pattern `{pat}` not allowed by base"));
            }
        }

        if base.include.is_empty() && !self.include.is_empty() {
            violations.push(
                "narrowed scan scope by setting `include` when base scans all paths".to_string(),
            );
        } else if !base.include.is_empty() && self.include != base.include {
            let base_inc: BTreeSet<&str> = base.include.iter().map(String::as_str).collect();
            for pat in &base.include {
                if !self.include.iter().any(|p| p == pat) {
                    violations.push(format!("removed base include pattern `{pat}`"));
                }
            }
            for pat in &self.include {
                if !base_inc.contains(pat.as_str()) {
                    violations.push(format!("added include pattern `{pat}` not in base"));
                }
            }
        }

        let langs = [
            ("rust", base.languages.rust, self.languages.rust),
            ("python", base.languages.python, self.languages.python),
            ("js", base.languages.js, self.languages.js),
            ("go", base.languages.go, self.languages.go),
            ("java", base.languages.java, self.languages.java),
            ("csharp", base.languages.csharp, self.languages.csharp),
            ("ruby", base.languages.ruby, self.languages.ruby),
            ("php", base.languages.php, self.languages.php),
            ("cpp", base.languages.cpp, self.languages.cpp),
            ("kotlin", base.languages.kotlin, self.languages.kotlin),
            ("swift", base.languages.swift, self.languages.swift),
        ];
        for (name, b, s) in langs {
            if b.unwrap_or(true) && !s.unwrap_or(true) {
                violations.push(format!("language `{name}` disabled (enabled in base)"));
            }
        }

        let mode_rank = |m: RuleMode| match m {
            RuleMode::Off => 0u8,
            RuleMode::Warning => 1,
            RuleMode::Error => 2,
        };
        for rule in RULES {
            let base_mode = base.effective_rule_mode(rule.id, rule.default_severity);
            let self_mode = self.effective_rule_mode(rule.id, rule.default_severity);
            if mode_rank(self_mode) < mode_rank(base_mode) {
                violations.push(format!(
                    "rule `{}` weakened from `{}` to `{}`",
                    rule.id,
                    base_mode.as_str(),
                    self_mode.as_str()
                ));
            }
        }

        let self_custom: BTreeMap<&str, &CustomRule> = self
            .custom_rules
            .iter()
            .map(|r| (r.id.as_str(), r))
            .collect();
        for base_rule in &base.custom_rules {
            let base_mode = base_rule.severity.unwrap_or(RuleMode::Warning);
            match self_custom.get(base_rule.id.as_str()) {
                None => violations.push(format!("base custom rule `{}` was removed", base_rule.id)),
                Some(self_rule) => {
                    let self_mode = self_rule.severity.unwrap_or(RuleMode::Warning);
                    if mode_rank(self_mode) < mode_rank(base_mode) {
                        violations.push(format!(
                            "custom rule `{}` weakened from `{}` to `{}`",
                            base_rule.id,
                            base_mode.as_str(),
                            self_mode.as_str()
                        ));
                    }
                    if self_rule.pattern != base_rule.pattern {
                        violations.push(format!(
                            "custom rule `{}` pattern differs from base",
                            base_rule.id
                        ));
                    }
                }
            }
        }

        if !violations.is_empty() {
            bail!(
                "policy weakens --policy-base:\n  - {}",
                violations.join("\n  - ")
            );
        }

        Ok(())
    }
}

pub fn is_valid_rule_selector(key: &str) -> bool {
    if key == "*" {
        return true;
    }
    if let Some(prefix) = key.strip_suffix("/*") {
        return matches!(
            prefix,
            "rust"
                | "python"
                | "js"
                | "go"
                | "java"
                | "csharp"
                | "ruby"
                | "php"
                | "cpp"
                | "kotlin"
                | "swift"
                | "ci"
                | "deep"
                | "diff"
                | "agent"
        );
    }
    RULES.iter().any(|r| r.id == key)
}

fn normalize_path(path: &str) -> String {
    let s = path.replace('\\', "/");
    s.strip_prefix("./").unwrap_or(&s).to_string()
}

/// Lightweight glob matcher supporting `*`, `**`, and `?` over normalized forward-slash paths.
pub fn glob_match(pattern: &str, path: &str) -> bool {
    if pattern.len() > MAX_GLOB_PATTERN_LEN {
        return false;
    }
    let pat_norm = normalize_path(pattern);
    let path_norm = normalize_path(path);
    let pat: Vec<char> = pat_norm.chars().collect();
    let txt: Vec<char> = path_norm.chars().collect();
    let mut memo = vec![vec![None; txt.len() + 1]; pat.len() + 1];
    glob_match_dp(&pat, &txt, 0, 0, &mut memo)
}

fn glob_match_dp(
    pat: &[char],
    txt: &[char],
    pi: usize,
    ti: usize,
    memo: &mut [Vec<Option<bool>>],
) -> bool {
    if let Some(cached) = memo[pi][ti] {
        return cached;
    }

    let matched = if pi == pat.len() {
        ti == txt.len()
    } else if pat[pi] == '*' && pi + 1 < pat.len() && pat[pi + 1] == '*' {
        // Handle `**/` matching zero or more path segments (e.g., `tests/**/foo.rs` matches `tests/foo.rs`).
        let skip_slash = if pi + 2 < pat.len() && pat[pi + 2] == '/' {
            glob_match_dp(pat, txt, pi + 3, ti, memo)
        } else {
            false
        };
        skip_slash
            || glob_match_dp(pat, txt, pi + 2, ti, memo)
            || (ti < txt.len() && glob_match_dp(pat, txt, pi, ti + 1, memo))
    } else if pat[pi] == '*' {
        glob_match_dp(pat, txt, pi + 1, ti, memo)
            || (ti < txt.len() && txt[ti] != '/' && glob_match_dp(pat, txt, pi, ti + 1, memo))
    } else if pat[pi] == '?' {
        ti < txt.len() && txt[ti] != '/' && glob_match_dp(pat, txt, pi + 1, ti + 1, memo)
    } else {
        ti < txt.len() && pat[pi] == txt[ti] && glob_match_dp(pat, txt, pi + 1, ti + 1, memo)
    };

    memo[pi][ti] = Some(matched);
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn include_and_ignore_globs_match_windows_and_posix_paths() {
        let cases = [
            ("src/*.rs", "src/main.rs", true),
            ("src/*.rs", "src/lib/main.rs", false),
            ("src/**/*.rs", "src/main.rs", true),
            ("src/**/*.rs", "src/lib/main.rs", true),
            ("src/**/*.rs", "src/lib/sub/main.rs", true),
            ("src/**/*.rs", "src/lib/main.cpp", false),
            ("src/test?.rs", "src/test1.rs", true),
            ("src/test?.rs", "src/test12.rs", false),
        ];

        for (pattern, path, matches) in cases {
            let include_cfg = Config {
                include: vec![pattern.to_string()],
                ..Config::default()
            };

            let ignore_cfg = Config {
                ignore: vec![pattern.to_string()],
                ..Config::default()
            };

            let windows = path.replace('/', "\\");

            for input in [path, windows.as_str()] {
                assert_eq!(
                    include_cfg.should_scan_path(input),
                    matches,
                    "include: {pattern} vs {input}"
                );

                assert_eq!(
                    ignore_cfg.should_scan_path(input),
                    !matches,
                    "ignore: {pattern} vs {input}"
                );
            }
        }
    }

    #[test]
    fn invalid_config_values_report_the_offending_key_or_value() {
        let cases = [
            ("bogus_key = true", "unknown field `bogus_key`"),
            ("[languages]\nrstu = true", "unknown field `rstu`"),
            ("profile = \"turbo\"", "unknown variant `turbo`"),
            ("fail_on = \"fatal\"", "unknown variant `fatal`"),
            (
                "[rules]\n\"rust/added-ignore\" = \"fatal\"",
                "unknown variant `fatal`",
            ),
            (
                "[rules]\n\"rust/does-not-exist\" = \"off\"",
                "unknown rule `rust/does-not-exist`",
            ),
            ("include = [", "invalid array"),
        ];
        for (input, expected) in cases {
            let err = Config::from_toml_str(input).unwrap_err().to_string();
            assert!(err.contains(expected), "{input}: {err}");
        }
    }

    #[test]
    fn malformed_config_file_reports_its_path_and_parse_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DEFAULT_CONFIG_FILENAME);
        fs::write(&path, "profile = \"turbo\"").unwrap();
        let err = format!("{:#}", Config::from_file(&path).unwrap_err());
        assert!(
            err.contains(&format!("failed to parse config file `{}`", path.display())),
            "{err}"
        );
        assert!(err.contains("unknown variant `turbo`"), "{err}");
    }

    #[test]
    fn empty_and_minimal_config_files_preserve_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DEFAULT_CONFIG_FILENAME);
        for (input, src_only) in [("", false), ("include = [\"src/**\"]", true)] {
            fs::write(&path, input).unwrap();
            let cfg = Config::from_file(&path).unwrap();
            assert_eq!(cfg.active_profile(), Profile::Standard);
            assert!(cfg.allows_inline_comments());
            assert!(cfg.is_language_enabled(Language::Rust));
            assert!(cfg.is_language_enabled(Language::Python));
            assert!(!cfg.should_fail(0, 0));
            assert!(cfg.should_fail(0, 1));
            assert!(cfg.should_scan_path("src/lib.rs"));
            assert_eq!(cfg.should_scan_path("tests/check.rs"), !src_only);
            assert_eq!(
                cfg.effective_rule_mode("rust/added-ignore", Severity::Error),
                RuleMode::Error
            );
        }
    }

    #[test]
    fn exact_rule_override_reenables_only_the_named_rule() {
        let cfg = Config::from_toml_str(
            r#"
[rules]
"*" = "off"
"rust/*" = "off"
"rust/added-ignore" = "warn"
"#,
        )
        .unwrap();
        assert_eq!(
            cfg.effective_rule_mode("rust/added-ignore", Severity::Error),
            RuleMode::Warning
        );
        assert_eq!(
            cfg.effective_rule_mode("rust/added-allow", Severity::Error),
            RuleMode::Off
        );
        assert_eq!(
            cfg.effective_rule_mode("python/added-skip", Severity::Error),
            RuleMode::Off
        );
    }

    #[test]
    fn ignore_takes_precedence_over_include() {
        let cfg = Config {
            include: vec!["src/**/*.rs".to_string()],
            ignore: vec!["src/generated/**".to_string()],
            ..Config::default()
        };

        for path in ["src/generated/main.rs", r"src\generated\main.rs"] {
            assert!(!cfg.should_scan_path(path), "{path}");
        }

        for path in ["src/lib/main.rs", r"src\lib\main.rs"] {
            assert!(cfg.should_scan_path(path), "{path}");
        }
    }

    #[test]
    fn policy_base_allows_monotonic_tightening() {
        let base = Config::from_toml_str(
            r#"
profile = "standard"
fail_on = "error"
allow_inline_comments = true
max_errors = 2
max_warnings = 5
ignore = ["vendor/**", "dist/**"]
[languages]
rust = true
python = true
"#,
        )
        .unwrap();
        let tighter = Config::from_toml_str(
            r#"
profile = "strict"
fail_on = "warning"
allow_inline_comments = false
max_errors = 0
max_warnings = 1
ignore = ["vendor/**"]
[languages]
rust = true
python = true
[rules]
"rust/added-ignore" = "error"
"#,
        )
        .unwrap();
        assert!(tighter.enforce_monotonic_base(&base).is_ok());
    }

    #[test]
    fn policy_base_rejects_every_kind_of_weakening() {
        let base = Config::from_toml_str(
            r#"
profile = "strict"
fail_on = "warning"
allow_inline_comments = false
max_errors = 0
max_warnings = 2
ignore = ["vendor/**"]
include = ["src/**", "tests/**"]
[languages]
rust = true
[rules]
"rust/added-ignore" = "error"
[[custom_rules]]
id = "custom/no-skip"
pattern = "SKIP_ME"
severity = "error"
message = "no skip"
"#,
        )
        .unwrap();
        let weaker = Config::from_toml_str(
            r#"
profile = "fast"
fail_on = "never"
allow_inline_comments = true
max_errors = 1
max_warnings = 5
ignore = ["vendor/**", "tests/**"]
include = ["src/**"]
[languages]
rust = false
[rules]
"rust/added-ignore" = "off"
[[custom_rules]]
id = "custom/no-skip"
pattern = "OTHER"
severity = "warn"
message = "no skip"
"#,
        )
        .unwrap();
        let err = weaker
            .enforce_monotonic_base(&base)
            .unwrap_err()
            .to_string();
        for expected in [
            "profile weakened",
            "fail_on weakened",
            "allow_inline_comments weakened",
            "max_errors raised",
            "max_warnings raised",
            "added ignore pattern `tests/**`",
            "removed base include pattern `tests/**`",
            "language `rust` disabled",
            "rule `rust/added-ignore` weakened",
            "custom rule `custom/no-skip` weakened",
            "custom rule `custom/no-skip` pattern differs from base",
        ] {
            assert!(err.contains(expected), "missing `{expected}` in:\n{err}");
        }
    }

    #[test]
    fn policy_base_rejects_removed_max_limits_and_narrowed_include() {
        let base = Config::from_toml_str(
            r#"
max_errors = 0
max_warnings = 0
"#,
        )
        .unwrap();
        let candidate = Config::from_toml_str(
            r#"
include = ["src/**"]
"#,
        )
        .unwrap();
        let err = candidate
            .enforce_monotonic_base(&base)
            .unwrap_err()
            .to_string();
        assert!(err.contains("max_errors removed"), "{err}");
        assert!(err.contains("max_warnings removed"), "{err}");
        assert!(err.contains("narrowed scan scope"), "{err}");
    }
}
