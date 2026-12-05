//! The `[publish]` table: whether a release pushes, what it runs after the tag exists, and how long
//! each command may take.
//!
//! A table beside its struct, the way `[git]`, `[release_notes]` and `[[artifact]]` are: `types.rs`
//! sits under a recorded source-line cap (`tests/source_line_budget.rs`) that it may shrink past but
//! never grow through, so the table lives here and `types.rs` re-exports it unchanged.

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Publish {
    #[serde(default)]
    pub push: bool,
    #[serde(default)]
    pub commands: Vec<String>,
    pub default_timeout: Option<u64>,
}
