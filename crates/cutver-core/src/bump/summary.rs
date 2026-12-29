//! What one run did, as `--json`, `--report` and the CI output channel read it.
//!
//! Moved out of [`crate::bump::types`] when the `[needs.<phase>]` guard (#326 gap 8) needed a variant
//! for the met/none decision in an enum that had reached the 400-line ceiling (Pillar V.4). The type
//! and its two predicates are unchanged, and `crate::bump::Summary` is still the path every reader
//! uses.

use semver::Version;

use super::types::Touched;

#[derive(Debug, serde::Serialize)]
pub struct Summary {
    pub source: String,
    pub current: Version,
    pub next: Version,
    pub dry_run: bool,
    pub preflight: Vec<crate::preflight::Step>,
    pub touched: Vec<Touched>,
    pub changelog: Option<String>,
    pub commit_message: String,
    /// The release commit sha, empty on a dry run where no commit is created.
    pub commit: String,
    pub tag: String,
    pub tag_skipped: bool,
    pub floating_tag: Option<String>,
    pub pre_bump: Option<String>,
    pub post_bump: Option<String>,
    pub warnings: Vec<String>,
    pub publish_push: bool,
    pub publish_push_command: Option<String>,
    pub publish_commands: Vec<String>,
    /// True when the run stopped before publishing: the tag, its pushes, `[publish] commands` and
    /// the post-release plugins wait for `cutver publish` (#259).
    pub deferred: bool,
    pub rationale: Option<crate::conventional::BumpRationale>,
    pub root_dir: Option<std::path::PathBuf>,
    /// Rendered release notes or declared `[release_notes]` body for this release (#499).
    pub notes: Option<String>,
}

impl Summary {
    /// The run releases nothing: it settles on the version the workspace already carries, so the tag
    /// it would name is one it skipped creating (#326 D1a, and what the tree calls a no-op).
    pub fn no_op(&self) -> bool {
        self.current == self.next && self.tag_skipped
    }

    /// The run published a release, which neither a rehearsal nor a no-op did — the one authority
    /// `--json`, `--report` and the CI output channel read (#326 D1a).
    pub fn released(&self) -> bool {
        !self.dry_run && !self.no_op()
    }
}
