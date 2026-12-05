//! The `[hooks]` table: the two commands a release runs around its manifest edits.
//!
//! A table beside its struct, the way `[git]`, `[release_notes]` and `[[artifact]]` are: `types.rs`
//! sits under a recorded source-line cap (`tests/source_line_budget.rs`) that it may shrink past but
//! never grow through, so the table lives here and `types.rs` re-exports it unchanged.

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Hooks {
    pub pre_bump: Option<String>,
    pub post_bump: Option<String>,
    /// `[hooks] default_timeout`: seconds a hook may run before it is killed, in the same unit and
    /// with the same default as `[preflight] default_timeout` and `[publish] default_timeout`.
    #[serde(default)]
    pub default_timeout: Option<u64>,
}
