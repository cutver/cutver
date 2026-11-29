//! The `[release_notes]` table: where the notes for a tag live, and the floor above which the gate
//! holds every published tag accountable.
//!
//! Both keys are optional so an existing `cutver.toml` keeps parsing, and `dir` defaults to the
//! convention the checker and the release workflow already assume.

use serde::Deserialize;

/// Where release notes live and which tags the gate is responsible for.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseNotes {
    /// Directory holding `<tag>.md`, relative to the project root.
    #[serde(default = "default_notes_dir")]
    pub dir: String,
    /// Adoption floor as a tag-shaped version (`0.20.0` or `v0.20.0`, the prefix is stripped). Tags
    /// strictly older than this are history, not debt. `None` means no floor.
    #[serde(default)]
    pub since: Option<String>,
}

impl Default for ReleaseNotes {
    fn default() -> Self {
        Self {
            dir: default_notes_dir(),
            since: None,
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
