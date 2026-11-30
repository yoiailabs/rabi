//! Committed risk-policy schema and root-anchored glob matching.
use std::fmt;

use serde::{Deserialize, Serialize};

use super::classifier_provider::Provider;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tier {
    Low,
    Medium,
    #[default]
    High,
}

impl fmt::Display for Tier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Policy {
    schema: u32,
    #[serde(default)]
    pub default_tier: Tier,
    #[serde(default, rename = "rule")]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub limits: Limits,
    #[serde(default)]
    pub kinds: Kinds,
    #[serde(default)]
    pub ci: Ci,
    #[serde(default)]
    pub merge: Merge,
    #[serde(default)]
    pub approval: Approval,
    #[serde(default)]
    pub classifier: Classifier,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            schema: 1,
            default_tier: Tier::High,
            rules: Vec::new(),
            limits: Limits::default(),
            kinds: Kinds::default(),
            ci: Ci::default(),
            merge: Merge::default(),
            approval: Approval::default(),
            classifier: Classifier::default(),
        }
    }
}

impl Policy {
    /// Lifecycle policy consumers treat absent and blank base policies as defaults.
    pub(super) fn load(bytes: Option<&[u8]>) -> Result<Self> {
        let Some(bytes) = bytes.filter(|bytes| !bytes.iter().all(u8::is_ascii_whitespace)) else {
            return Ok(Self::default());
        };
        Self::parse(
            std::str::from_utf8(bytes)
                .map_err(|_| Error::msg("Invalid .rabi/policy.toml: policy must be UTF-8"))?,
        )
    }

    pub fn parse(text: &str) -> Result<Self> {
        let policy: Self = toml_edit::de::from_str(text)
            .map_err(|error| Error::msg(format!("Invalid risk policy: {error}")))?;
        if policy.schema != 1 {
            return Err(Error::msg("Invalid risk policy schema: expected 1"));
        }
        for (index, rule) in policy.rules.iter().enumerate() {
            if rule.paths.is_empty() {
                return Err(Error::msg(format!(
                    "Invalid risk policy rule[{index}].paths: must not be empty"
                )));
            }
            for path in &rule.paths {
                if path.is_empty() || path.contains('\0') {
                    return Err(Error::msg(format!("Invalid risk policy rule[{index}].paths: patterns must be nonempty and NUL-free")));
                }
                if path.starts_with('/') || path.ends_with('/') || path.contains("//") {
                    return Err(Error::msg(format!(
                        "Invalid risk policy rule[{index}].paths: patterns must be root-relative without leading, trailing, or repeated slashes"
                    )));
                }
            }
            if rule.tier.is_none() && !rule.floor {
                return Err(Error::msg(format!(
                    "Invalid risk policy rule[{index}].tier: required unless floor = true"
                )));
            }
        }
        for (key, limit) in [
            ("max-changed-lines", policy.limits.max_changed_lines),
            ("max-files", policy.limits.max_files),
        ] {
            if limit == Some(0) {
                return Err(Error::msg(format!(
                    "Invalid risk policy limits.{key}: must be positive"
                )));
            }
        }
        if policy.ci.app.trim().is_empty()
            || policy.ci.required.iter().any(|check| {
                check.name().trim().is_empty()
                    || check
                        .app(&policy.ci)
                        .is_some_and(|app| app.trim().is_empty())
                    || check
                        .creator()
                        .is_some_and(|creator| creator.trim().is_empty())
            })
        {
            return Err(Error::msg(
                "Invalid risk policy ci: names, apps and creators must not be empty",
            ));
        }
        if policy.merge.auto.contains(&Tier::High) {
            return Err(Error::msg(
                "Invalid risk policy merge.auto: high cannot auto-merge",
            ));
        }
        if policy
            .approval
            .approvers
            .iter()
            .any(|login| login.trim().is_empty())
        {
            return Err(Error::msg(
                "Invalid risk policy approval.approvers: logins must not be empty",
            ));
        }
        if policy
            .classifier
            .model
            .as_deref()
            .is_some_and(|model| model.trim().is_empty() || model.starts_with('-'))
        {
            return Err(Error::msg(
                "Invalid risk policy classifier.model: must be non-empty and must not start with '-'",
            ));
        }
        Ok(policy)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Classifier {
    pub doc: Option<String>,
    pub model: Option<String>,
    pub provider: Option<Provider>,
}

impl Classifier {
    pub(super) fn model_for(&self, provider: Provider) -> Option<&str> {
        if self.provider.unwrap_or_default() == provider {
            self.model.as_deref()
        } else {
            None
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Merge {
    pub auto: Vec<Tier>,
    pub method: MergeMethod,
    pub delete_branch: bool,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MergeMethod {
    #[default]
    Squash,
    Merge,
    Rebase,
}

impl MergeMethod {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Squash => "--squash",
            Self::Merge => "--merge",
            Self::Rebase => "--rebase",
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Approval {
    pub approvers: Vec<String>,
}

fn default_app() -> String {
    "github-actions".into()
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Ci {
    pub required: Vec<RequiredCheck>,
    pub app: String,
}

impl Default for Ci {
    fn default() -> Self {
        Self {
            required: Vec::new(),
            app: default_app(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum RequiredCheck {
    Name(String),
    Issued(CheckIssuer),
    Status(StatusIssuer),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckIssuer {
    name: String,
    app: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StatusIssuer {
    name: String,
    creator: String,
}

impl RequiredCheck {
    pub fn name(&self) -> &str {
        match self {
            Self::Name(name) => name,
            Self::Issued(check) => &check.name,
            Self::Status(status) => &status.name,
        }
    }
    pub fn app<'a>(&'a self, ci: &'a Ci) -> Option<&'a str> {
        match self {
            Self::Name(_) => Some(&ci.app),
            Self::Issued(check) => Some(&check.app),
            Self::Status(_) => None,
        }
    }
    pub fn creator(&self) -> Option<&str> {
        match self {
            Self::Status(status) => Some(&status.creator),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    pub paths: Vec<String>,
    pub tier: Option<Tier>,
    #[serde(default)]
    pub floor: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Limits {
    pub max_changed_lines: Option<u64>,
    pub max_files: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Kinds {
    pub binary: Tier,
    pub symlink: Tier,
    pub submodule: Tier,
    pub exec_bit: Tier,
}

/// Full, case-sensitive match against a repository-relative UTF-8 path.
/// `*` and `?` never cross `/`; `**` can cross `/`, and `**/` can also
/// consume zero directories. All other characters are literal, including dots,
/// brackets, backslashes, and `!`. No implicit basename or prefix matching.
pub(super) fn glob_matches(pattern: &str, path: &str) -> bool {
    #[derive(Clone, Copy)]
    enum Token {
        Literal(char),
        Any,
        Star,
        Globstar,
        Directories,
    }

    let mut tokens = Vec::new();
    let mut characters = pattern.chars().peekable();
    while let Some(character) = characters.next() {
        let token = match character {
            '*' => {
                let mut recursive = false;
                while characters.peek() == Some(&'*') {
                    characters.next();
                    recursive = true;
                }
                if recursive && characters.peek() == Some(&'/') {
                    characters.next();
                    Token::Directories
                } else if recursive {
                    Token::Globstar
                } else {
                    Token::Star
                }
            }
            '?' => Token::Any,
            literal => Token::Literal(literal),
        };
        tokens.push(token);
    }
    let path: Vec<char> = path.chars().collect();
    let mut next = vec![false; path.len() + 1];
    next[path.len()] = true;
    for token in tokens.into_iter().rev() {
        let mut current = vec![false; path.len() + 1];
        let mut directory_match = false;
        for offset in (0..=path.len()).rev() {
            // A **/ token consumes complete directories, never a partial name.
            if offset < path.len() && path[offset] == '/' {
                directory_match |= current[offset + 1];
            }
            current[offset] = match token {
                Token::Directories => next[offset] || directory_match,
                Token::Globstar => next[offset] || (offset < path.len() && current[offset + 1]),
                Token::Star => {
                    next[offset]
                        || (offset < path.len() && path[offset] != '/' && current[offset + 1])
                }
                Token::Any => offset < path.len() && path[offset] != '/' && next[offset + 1],
                Token::Literal(literal) => {
                    offset < path.len() && path[offset] == literal && next[offset + 1]
                }
            };
        }
        next = current;
    }
    next[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_loader_defaults_only_absent_or_whitespace_policy() {
        for bytes in [None, Some(b"".as_slice()), Some(b" \t\r\n".as_slice())] {
            let policy = Policy::load(bytes).unwrap();
            assert_eq!(policy.default_tier, Tier::High);
            assert!(policy.rules.is_empty());
            assert!(policy.ci.required.is_empty());
            assert!(policy.merge.auto.is_empty());
            assert!(policy.approval.approvers.is_empty());
            assert!(policy.classifier.doc.is_none());
        }
        assert_eq!(
            Policy::load(Some(b"schema=1\ndefault-tier='low'"))
                .unwrap()
                .default_tier,
            Tier::Low
        );
        for bytes in [
            b"# schema is still required".as_slice(),
            b"schema=2",
            b"\xff",
        ] {
            assert!(Policy::load(Some(bytes)).is_err());
        }
        assert!(Policy::parse(" \t\r\n").is_err());
    }

    #[test]
    fn glob_table() {
        for (pattern, path, expected) in [
            ("docs/*", "docs/a", true),
            ("Docs/**", "docs/a", false),
            ("docs/*", "docs/a/b", false),
            ("docs/**", "docs/a/b", true),
            ("docs/**", "docsx/a", false),
            ("docs/**", "docs", false),
            ("docs/**", "nested/docs/a", false),
            ("**/a", "a", true),
            ("**/a", "fooa", false),
            ("***/a", "fooa", false),
            ("docs/**/a", "docs/fooa", false),
            ("a/**/b", "a/xb", false),
            ("**/a", "one/two/a", true),
            ("docs/**/a", "docs/a", true),
            ("docs/**/a", "docs/x/y/a", true),
            ("*", ".hidden", true),
            (".github/**", ".github/workflows/check.yml", true),
            ("docs/?", "docs/é", true),
            ("docs/?", "docs/ab", false),
            ("docs/?", "docs//", false),
            ("readme", "nested/readme", false),
            ("/readme", "readme", false),
            ("a[bc]", "ab", false),
            ("a[bc]", "a[bc]", true),
        ] {
            assert_eq!(
                glob_matches(pattern, path),
                expected,
                "{pattern:?} {path:?}"
            );
        }
    }

    #[test]
    fn invalid_policy_table() {
        for (text, key) in [
            ("schema = 2", "schema"),
            ("schema = 1\n[classifier]\nmodel = '-x'", "classifier.model"),
            ("schema = 1\n[classifier]\nmodel = ' '", "classifier.model"),
            ("default-tier = 'low'", "schema"),
            ("schema = 1\nunknown = true", "unknown"),
            ("schema = 1\ndefault-tier = 'safe'", "default-tier"),
            ("schema = 1\n[[rule]]\npaths = []\ntier = 'low'", "paths"),
            ("schema = 1\n[[rule]]\npaths = ['docs/**']", "tier"),
            (
                "schema = 1\n[[rule]]\npaths = ['docs/**']\nfloor = false",
                "tier",
            ),
            ("schema = 1\n[[rule]]\npaths = ['']\ntier = 'low'", "paths"),
            (
                "schema = 1\n[[rule]]\npaths = ['/docs/**']\ntier = 'low'",
                "rule[0].paths",
            ),
            (
                "schema = 1\n[[rule]]\npaths = ['docs/']\ntier = 'low'",
                "rule[0].paths",
            ),
            (
                "schema = 1\n[[rule]]\npaths = ['docs//a']\ntier = 'low'",
                "rule[0].paths",
            ),
            (
                "schema = 1\n[[rule]]\npaths = 'docs/**'\ntier = 'low'",
                "paths",
            ),
            ("schema = 1\n[[rule]]\npaths = ['a']\ntier = 'bad'", "tier"),
            (
                "schema = 1\n[[rule]]\npaths = ['a']\nfloor = true\nextra = 1",
                "extra",
            ),
            ("schema = 1\n[limits]\nmax-files = 0", "max-files"),
            (
                "schema = 1\n[limits]\nmax-changed-lines = -1",
                "max-changed-lines",
            ),
            ("schema = 1\n[limits]\nmax-files = '2'", "max-files"),
            ("schema = 1\n[limits]\nextra = 1", "extra"),
            ("schema = 1\n[kinds]\nbinary = 'bad'", "binary"),
            ("schema = 1\n[kinds]\nextra = 'low'", "extra"),
        ] {
            let error = Policy::parse(text).expect_err(text).to_string();
            assert!(error.contains(key), "{key}: {error}");
        }
    }
}

#[cfg(test)]
mod ci_tests {
    use super::*;
    #[test]
    fn status_policy_tables() {
        let policy = Policy::parse("schema=1\n[ci]\nrequired=['Rust fmt', {name='Rust test',app='github-actions'}, {name='signoff',creator='maintainer-login'}]").unwrap();
        let status = &policy.ci.required[2];
        assert_eq!(status.name(), "signoff");
        assert_eq!(status.creator(), Some("maintainer-login"));
        assert_eq!(status.app(&policy.ci), None);
        assert_eq!(policy.ci.required[0].creator(), None);
        for table in [
            "{name='signoff'}",
            "{creator='maintainer-login'}",
            "{name='',creator='maintainer-login'}",
            "{name='  ',creator='maintainer-login'}",
            "{name='signoff',creator=''}",
            "{name='signoff',creator='  '}",
            "{name='signoff',creator=1}",
            "{name='signoff',creator='maintainer-login',app='github-actions'}",
            "{name='signoff',creator='maintainer-login',extra=true}",
        ] {
            assert!(
                Policy::parse(&format!("schema=1\n[ci]\nrequired=[{table}]")).is_err(),
                "{table}"
            );
        }
        assert!(Policy::parse("schema=1\n[ci]\ncreator='maintainer-login'").is_err());
    }

    #[test]
    fn ci_policy_table() {
        for (text, valid, names) in [
            ("[ci]", true, vec![]),
            ("[ci]\nrequired = []", true, vec![]),
            (
                "[ci]\nrequired = ['Rust fmt', {name='Rust test', app='custom'}]",
                true,
                vec![("Rust fmt", "github-actions"), ("Rust test", "custom")],
            ),
            (
                "[ci]\napp='custom'\nrequired=['test']",
                true,
                vec![("test", "custom")],
            ),
            ("[ci]\nother=true", false, vec![]),
            ("[ci]\nrequired=['']", false, vec![]),
            ("[ci]\nrequired=[{name=' ',app='custom'}]", false, vec![]),
            ("[ci]\nrequired=[{name='test',app=''}]", false, vec![]),
            ("[ci]\napp=''", false, vec![]),
            (
                "[ci]\nrequired=[{name='test',app='custom',extra=true}]",
                false,
                vec![],
            ),
            ("[ci]\nrequired=[{name='test'}]", false, vec![]),
            ("[ci]\nrequired=[{name=1,app='custom'}]", false, vec![]),
            ("[ci]\nrequired=[{name='test',app=1}]", false, vec![]),
            ("[ci]\nrequired='test'", false, vec![]),
            ("[ci]\nrequired=[true]", false, vec![]),
            ("[ci]\napp=1", false, vec![]),
        ] {
            let policy = Policy::parse(&format!("schema=1\n{text}"));
            assert_eq!(policy.is_ok(), valid, "{text}: {policy:?}");
            if let Ok(policy) = policy {
                assert_eq!(
                    policy
                        .ci
                        .required
                        .iter()
                        .map(|check| (check.name(), check.app(&policy.ci).unwrap()))
                        .collect::<Vec<_>>(),
                    names,
                    "{text}"
                );
            }
        }
    }
}

#[cfg(test)]
mod merge_tests {
    use super::*;
    #[test]
    fn merge_policy_table() {
        for (text, valid) in [
            ("", true),
            ("[merge]", true),
            ("[approval]", true),
            ("[merge]\nauto=['low','medium']\nmethod='merge'", true),
            (
                "[merge]\nauto=[]\nmethod='rebase'\n[approval]\napprovers=['maintainer']",
                true,
            ),
            ("[merge]\nmethod='squash'", true),
            ("[merge]\ndelete-branch=true", true),
            ("[merge]\ndelete-branch=false", true),
            ("[merge]\ndelete-branch='true'", false),
            ("[merge]\nauto=['high']", false),
            ("[merge]\nauto=['unknown']", false),
            ("[merge]\nauto='low'", false),
            ("[merge]\nauto=[1]", false),
            ("[merge]\nmethod='auto'", false),
            ("[merge]\nmethod=1", false),
            ("[merge]\nunknown=true", false),
            ("[approval]\nunknown=true", false),
            ("[approval]\napprovers='maintainer'", false),
            ("[approval]\napprovers=[1]", false),
            ("[approval]\napprovers=[' ']", false),
        ] {
            let parsed = Policy::parse(&format!("schema=1\n{text}"));
            assert_eq!(parsed.is_ok(), valid, "{text}: {parsed:?}");
        }
        let policy = Policy::default();
        assert!(policy.merge.auto.is_empty());
        assert!(!policy.merge.delete_branch);
        assert!(policy.approval.approvers.is_empty());
        assert_eq!(policy.merge.method.flag(), "--squash");
    }
}
