//! Additional `lifecycle.v1` event DTOs across the two-phase release pipeline (ADR-0019).

use serde::{Deserialize, Serialize};

/// Payload delivered to `on_post_commit` immediately after the release commit lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostCommitPayload {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_pre_publish` before creating or pushing tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PrePublishPayload {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_post_tag` immediately after creating the local annotated tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostTagPayload {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_post_push` after pushing commit and tag refs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostPushPayload {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    #[serde(default)]
    pub pushed_refs: Vec<String>,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

/// Payload delivered to `on_pre_promote` before a prerelease promotion writes to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PrePromotePayload {
    pub root_dir: String,
    pub current_version: String,
    pub next_version: String,
    pub tag_name: String,
    pub channel: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

/// Payload delivered to `on_post_promote` after a prerelease promotion finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostPromotePayload {
    pub root_dir: String,
    pub current_version: String,
    pub next_version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub channel: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

/// Payload delivered to `on_post_notes_sync` after `cutver release notes-sync` completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PostNotesSyncPayload {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub source: String,
    pub plugin: String,
    pub changed: bool,
    pub dry_run: bool,
}

/// Best-effort payload delivered to `on_rollback` after a failed `MutationTransaction` reverts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RollbackPayload {
    pub root_dir: String,
    pub current_version: String,
    pub next_version: String,
    pub tag_name: String,
    pub error: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

/// Best-effort payload delivered to `on_publish_failed` after a post-tag publish step fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PublishFailedPayload {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub step: String,
    pub error: String,
    pub resume_command: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}
