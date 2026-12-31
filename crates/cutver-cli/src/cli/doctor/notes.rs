//! The release-notes half of the diagnosis, as data.
//!
//! `doctor` reports what it found, not what it rendered: the same object feeds `--json` and the drift
//! block the human reads, so a CI job and a maintainer cannot be told different things.

use serde::Serialize;

use crate::bump::NotesDrift;

/// Notes drift in the shape `doctor --json` publishes.
#[derive(Debug, Serialize)]
pub struct NotesDriftJson {
    /// Tags in scope whose notes file is absent, unreadable or blank.
    pub missing_files: Vec<String>,
    /// Breaking commits a tag's notes never name.
    pub unreferenced_breaking: Vec<BreakingJson>,
}

/// One breaking commit a notes file fails to name, reduced to what a reader must open.
#[derive(Debug, Serialize)]
pub struct BreakingJson {
    pub tag: String,
    pub short_hash: String,
}

impl NotesDriftJson {
    /// Projects a [`NotesDrift`].
    pub fn from_drift(drift: &NotesDrift) -> Self {
        Self {
            missing_files: drift.missing_files.clone(),
            unreferenced_breaking: drift
                .unreferenced_breaking
                .iter()
                .map(|breaking| BreakingJson {
                    tag: breaking.tag.clone(),
                    short_hash: breaking.short_hash.clone(),
                })
                .collect(),
        }
    }

    /// True when neither rule found anything.
    pub fn is_empty(&self) -> bool {
        self.missing_files.is_empty() && self.unreferenced_breaking.is_empty()
    }
}
