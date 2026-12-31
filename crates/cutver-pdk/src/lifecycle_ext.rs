//! Additional `lifecycle.v1` event DTOs across the two-phase release pipeline (ADR-0019).

use serde::{Deserialize, Serialize};

/// Payload delivered to `on_post_commit` immediately after the release commit lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostCommitPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version written into manifests.
    pub version: String,
    /// Target release tag name.
    pub tag_name: String,
    /// Commit SHA created for the release commit.
    pub commit_sha: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_pre_publish` before creating or pushing tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PrePublishPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version being published.
    pub version: String,
    /// Target release tag name.
    pub tag_name: String,
    /// Release commit SHA being published.
    pub commit_sha: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_post_tag` immediately after creating the local annotated tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostTagPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version associated with the tag.
    pub version: String,
    /// Created Git release tag name.
    pub tag_name: String,
    /// Commit SHA pointed to by the release tag.
    pub commit_sha: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_post_push` after pushing commit and tag refs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostPushPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version whose refs were pushed.
    pub version: String,
    /// Release tag name pushed to the remote.
    pub tag_name: String,
    /// Commit SHA pushed to the remote.
    pub commit_sha: String,
    /// Fully qualified Git refs pushed during this step.
    #[serde(default)]
    pub pushed_refs: Vec<String>,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_pre_promote` before a prerelease promotion writes to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PrePromotePayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Current prerelease version before promotion.
    pub current_version: String,
    /// Target promoted version.
    pub next_version: String,
    /// Target Git release tag name.
    pub tag_name: String,
    /// Target promotion channel (e.g. "stable", "rc").
    pub channel: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

/// Payload delivered to `on_post_promote` after a prerelease promotion finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostPromotePayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Previous prerelease version before promotion.
    pub current_version: String,
    /// Promoted version written into manifests.
    pub next_version: String,
    /// Target Git release tag name.
    pub tag_name: String,
    /// Commit SHA created for the promotion commit.
    pub commit_sha: String,
    /// Target promotion channel (e.g. "stable", "rc").
    pub channel: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

/// Payload delivered to `on_post_notes_sync` after `cutver release notes-sync` completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostNotesSyncPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version whose notes were synchronized.
    pub version: String,
    /// Existing Git release tag name.
    pub tag_name: String,
    /// Commit SHA referenced by the release tag.
    pub commit_sha: String,
    /// Path or input label describing the release-notes source.
    pub source: String,
    /// Name of the `forge.v1` plugin that synchronized the notes.
    pub plugin: String,
    /// Whether the remote release notes changed.
    pub changed: bool,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Best-effort payload delivered to `on_rollback` after a failed `MutationTransaction` reverts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RollbackPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Version restored after rollback.
    pub current_version: String,
    /// Target version that failed to apply.
    pub next_version: String,
    /// Target release tag name that was aborted.
    pub tag_name: String,
    /// Actionable failure message that triggered the rollback.
    pub error: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Best-effort payload delivered to `on_publish_failed` after a post-tag publish step fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PublishFailedPayload {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version whose closing publish phase failed.
    pub version: String,
    /// Release tag name already created for this run.
    pub tag_name: String,
    /// Release commit SHA already created for this run.
    pub commit_sha: String,
    /// Publish step identifier where failure occurred (e.g. "publish-1").
    pub step: String,
    /// Actionable failure message describing the publish error.
    pub error: String,
    /// Recommended recovery command to resume publishing safely.
    pub resume_command: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional workspace package name for independent per-package releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional target release channel (e.g. "stable", "alpha", "beta").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}
