//! The `[release_notes]` table: where the notes for a tag live, and the floor above which the gate
//! holds every published tag accountable.
//!
//! Both keys are optional so an existing `cutver.toml` keeps parsing, and `dir` defaults to the
//! convention the checker and the release workflow already assume.

use serde::Deserialize;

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
}

fn default_notes_dir() -> String {
    ".github/releases".into()
}
