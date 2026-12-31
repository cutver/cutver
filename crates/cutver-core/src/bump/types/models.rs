//! Data models shared across bump planning, execution, and reporting.

use semver::Version;

use super::Error;
use crate::config::glob::GlobError;

/// One unmet `[needs.<phase>]` declaration (#326 gap 8), boxed inside [`Error::NeedUnmet`].
#[derive(Debug)]
pub struct UnmetNeed {
    pub phase: String,
    pub kind: String,
    pub name: String,
    pub detail: String,
    pub site: String,
    pub fix: String,
}

impl UnmetNeed {
    /// The three clauses a run prints: the reason, then the site, then the remedy.
    pub fn text(&self) -> String {
        format!(
            "`[needs.{}]` in cutver.toml declares {} '{}', which this host does not meet: {}\n  Where: {}\n  Fix: {}",
            self.phase, self.kind, self.name, self.detail, self.site, self.fix
        )
    }
}

impl From<crate::semver_bump::PromotionError> for Error {
    fn from(error: crate::semver_bump::PromotionError) -> Self {
        Self::Promotion(Box::new(error))
    }
}

impl From<GlobError> for Error {
    fn from(error: GlobError) -> Self {
        match error {
            GlobError::OutsideWorkspace { pattern, root } => Error::ArtifactGlobEscapes { pattern, root },
            GlobError::Read { pattern, path, source } => Error::ArtifactGlobRead { pattern, path, source },
        }
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Touched {
    pub path: String,
    pub old: String,
    pub new: String,
}

#[derive(Debug, serde::Serialize)]
pub struct Drift {
    pub path: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct ChangelogDrift {
    pub missing_in_changelog: Vec<String>,
    pub orphan_sections: Vec<String>,
}

impl ChangelogDrift {
    pub fn is_empty(&self) -> bool {
        self.missing_in_changelog.is_empty() && self.orphan_sections.is_empty()
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Change {
    pub path: String,
    pub old: Version,
    /// What rollback restores. `None` means absent before run (#261).
    pub original: Option<String>,
    pub new: String,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BumpLevel {
    Patch,
    Minor,
    Major,
    Auto,
}

impl From<crate::semver_bump::Bump> for BumpLevel {
    fn from(b: crate::semver_bump::Bump) -> Self {
        match b {
            crate::semver_bump::Bump::Patch => BumpLevel::Patch,
            crate::semver_bump::Bump::Minor => BumpLevel::Minor,
            crate::semver_bump::Bump::Major => BumpLevel::Major,
        }
    }
}
