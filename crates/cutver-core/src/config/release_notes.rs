//! The `[release_notes]` table: where the notes for a tag live, and the floor above which the gate
//! holds every published tag accountable.
//!
//! Both keys are optional so an existing `cutver.toml` keeps parsing, and `dir` defaults to the
//! convention the checker and the release workflow already assume.

use semver::Version;
use serde::Deserialize;
use thiserror::Error;

use crate::git;

/// Validation error for the `[release_notes]` table.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReleaseNotesConfigError {
    #[error(
        "invalid `[release_notes] dir = \"{dir}\"` in cutver.toml: {reason}\n  Fix: declare a repository-relative directory inside the workspace, such as `.github/releases`."
    )]
    InvalidDir { dir: String, reason: String },
    #[error(
        "invalid `[release_notes] since = \"{since}\"` in cutver.toml: expected a valid SemVer version or tag-prefixed version (for example `0.20.0` or `v0.20.0`)."
    )]
    InvalidSince { since: String },
}

/// Where release notes live and which tags the gate is responsible for.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(from = "RawReleaseNotes")]
pub struct ReleaseNotes {
    /// Directory holding `<tag>.md`, relative to the project root.
    pub dir: String,
    /// Adoption floor as a tag-shaped version (`0.20.0` or `v0.20.0`, the prefix is stripped). Tags
    /// strictly older than this are history, not debt. `None` means no floor.
    pub since: Option<String>,
    /// True when `cutver.toml` declares this table, whatever it declares inside it.
    ///
    /// It is what opts a project into the release-notes gate ahead of a bump (S10): a defaulted value
    /// is what every configuration without the table holds, and it must gate nothing. The bit lives here
    /// rather than in `config::types` because that file sits at its line ceiling
    /// (`tests/source_line_budget.rs`), and it is set by this table's own deserializer, which serde only
    /// calls when the table exists.
    pub declared: bool,
}

impl Default for ReleaseNotes {
    fn default() -> Self {
        Self {
            dir: default_notes_dir(),
            since: None,
            declared: false,
        }
    }
}

/// The keys as written. Kept separate so the presence of the table can set `declared` without offering
/// a third key nobody may write: unknown keys are still rejected by `config::validation`.
#[derive(Deserialize)]
struct RawReleaseNotes {
    #[serde(default)]
    dir: Option<String>,
    #[serde(default)]
    since: Option<String>,
}

impl From<RawReleaseNotes> for ReleaseNotes {
    fn from(raw: RawReleaseNotes) -> Self {
        Self {
            dir: raw.dir.unwrap_or_else(default_notes_dir),
            since: raw.since,
            declared: true,
        }
    }
}

impl ReleaseNotes {
    /// The file a tag's notes must live in, as a repository-relative path with `/`.
    pub fn path_for(&self, tag: &str) -> String {
        format!("{}/{tag}.md", self.dir.trim_end_matches('/'))
    }

    /// Validates that `dir` stays confined inside the repository root and `since` parses as SemVer.
    pub fn validate(&self, tag_prefix: &str) -> Result<(), ReleaseNotesConfigError> {
        let trimmed = self.dir.trim();
        let trimmed_slash = trimmed.trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(ReleaseNotesConfigError::InvalidDir {
                dir: self.dir.clone(),
                reason: "directory must not be empty".to_string(),
            });
        }
        if trimmed_slash == "." || trimmed_slash == "./" {
            return Err(ReleaseNotesConfigError::InvalidDir {
                dir: self.dir.clone(),
                reason: "directory must not name the workspace root".to_string(),
            });
        }
        if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
            return Err(ReleaseNotesConfigError::InvalidDir {
                dir: self.dir.clone(),
                reason: "directory must be repository-relative without a drive or leading separator".to_string(),
            });
        }
        if trimmed.split(['/', '\\']).any(|part| part == "..") {
            return Err(ReleaseNotesConfigError::InvalidDir {
                dir: self.dir.clone(),
                reason: "directory must not contain '..' path traversal components".to_string(),
            });
        }
        if let Some(raw) = self.since.as_deref() {
            let prefix = git::TagPrefix::new(tag_prefix);
            let parsed = git::TagName::parse(raw)
                .ok()
                .and_then(|name| Version::parse(name.normalize_version(&prefix)).ok());
            if parsed.is_none() {
                return Err(ReleaseNotesConfigError::InvalidSince { since: raw.to_string() });
            }
        }
        Ok(())
    }
}

fn default_notes_dir() -> String {
    ".github/releases".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(dir: &str, since: Option<&str>) -> ReleaseNotes {
        ReleaseNotes {
            dir: dir.to_string(),
            since: since.map(str::to_string),
            declared: true,
        }
    }

    #[test]
    fn accepts_confined_dir_and_semver_since() {
        assert!(notes(".github/releases", Some("v0.20.0")).validate("v").is_ok());
        assert!(notes("docs/releases/", Some("0.20.0")).validate("v").is_ok());
        assert!(notes(".github/releases", None).validate("v").is_ok());
    }

    #[test]
    fn rejects_invalid_or_escaping_dir() {
        for bad in ["", "   ", ".", "./", "../outside", "docs/../../etc", "/abs", "C:\\abs"] {
            assert!(
                matches!(
                    notes(bad, None).validate("v"),
                    Err(ReleaseNotesConfigError::InvalidDir { .. })
                ),
                "expected InvalidDir for '{bad}'"
            );
        }
    }

    #[test]
    fn rejects_unparseable_since() {
        assert!(matches!(
            notes(".github/releases", Some("not-a-version")).validate("v"),
            Err(ReleaseNotesConfigError::InvalidSince { .. })
        ));
    }
}
