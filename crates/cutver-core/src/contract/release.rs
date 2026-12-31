//! Canonical machine-contract JSON documents for `release bump`, `release promote`, and
//! `release publish` (#498, ADR-0023).

use serde::Serialize;

use super::{Versioned, relativize_path};
use crate::bump::{PublishSummary, Summary};

/// Machine-readable result of a release (`bump` or `promote`) run.
///
/// Field declaration order is part of the pinned v1 JSON contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseDocument {
    pub released: bool,
    pub deferred: bool,
    pub version: String,
    pub tag: String,
    pub commit: String,
    pub floating_tag: Option<String>,
    pub publish_push_command: Option<String>,
    pub publish_commands: Vec<String>,
    pub manifests: Vec<ManifestChangeDoc>,
    pub changelog_path: Option<String>,
    pub commit_message: String,
    pub notes: Option<String>,
}

/// One manifest rewritten during a release run, with repo-relative forward-slash path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestChangeDoc {
    pub path: String,
    pub from: String,
    pub to: String,
}

impl ReleaseDocument {
    /// Projects an engine [`Summary`] into the canonical v1 machine document.
    pub fn from_summary(summary: &Summary) -> Self {
        let root_dir = summary.root_dir.as_deref();
        let manifests = summary
            .touched
            .iter()
            .map(|touched| ManifestChangeDoc {
                path: relativize_path(&touched.path, root_dir),
                from: touched.old.clone(),
                to: touched.new.clone(),
            })
            .collect();
        let changelog_path = summary.changelog.as_deref().map(|path| relativize_path(path, root_dir));
        Self {
            released: summary.released(),
            deferred: summary.deferred,
            version: summary.next.to_string(),
            tag: summary.tag.clone(),
            commit: summary.commit.clone(),
            floating_tag: summary.floating_tag.clone(),
            publish_push_command: summary.publish_push_command.clone(),
            publish_commands: summary.publish_commands.clone(),
            manifests,
            changelog_path,
            commit_message: summary.commit_message.clone(),
            notes: summary.notes.clone(),
        }
    }
}

/// Renders a [`Summary`] as the compact `Versioned` JSON envelope printed by `--json` / `--report`.
pub fn render_summary_json(summary: &Summary) -> Result<String, serde_json::Error> {
    let document = ReleaseDocument::from_summary(summary);
    serde_json::to_string(&Versioned::new(&document))
}

/// Machine-readable result of a closing publish phase (#404 S1).
///
/// Field declaration order is part of the pinned v1 JSON contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishDocument {
    pub tag: String,
    pub commit: String,
    pub dry_run: bool,
    pub tag_skipped: bool,
    pub pushed_refs: Vec<String>,
    pub floating_tag: Option<String>,
    pub floating_tag_moved: bool,
    pub publish_commands: Vec<CommandResultDoc>,
    pub post_release: PostReleaseDoc,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub publish_receipts: Vec<crate::bump::PublishPluginReceipt>,
}

/// One `[publish] commands` result with 1-based position and optional exit code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandResultDoc {
    pub position: usize,
    pub command: String,
    pub exit_code: Option<i32>,
}

/// The `on_post_release` dispatch outcome for a publish phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostReleaseDoc {
    pub dispatched: Vec<String>,
    pub left_alone: Vec<String>,
}

impl PublishDocument {
    /// Projects an engine [`PublishSummary`] into the canonical v1 machine document.
    pub fn from_summary(summary: &PublishSummary) -> Self {
        let published = !summary.dry_run;
        Self {
            tag: summary.tag.clone(),
            commit: summary.commit.clone(),
            dry_run: summary.dry_run,
            tag_skipped: summary.tag_skipped,
            pushed_refs: if published {
                summary.push_refs.clone()
            } else {
                Vec::new()
            },
            floating_tag: summary.floating_tag.clone(),
            floating_tag_moved: published && summary.floating_tag.is_some(),
            publish_commands: summary
                .publish_command_results
                .iter()
                .map(|result| CommandResultDoc {
                    position: result.position,
                    command: result.command.clone(),
                    exit_code: if published { result.exit_code } else { None },
                })
                .collect(),
            post_release: PostReleaseDoc {
                dispatched: summary.post_release_dispatched.clone(),
                left_alone: summary.post_release_left_alone.clone(),
            },
            publish_receipts: summary.publish_receipts.clone(),
        }
    }
}

/// Renders a [`PublishSummary`] as the compact `Versioned` JSON envelope printed by `--json`.
pub fn render_publish_json(summary: &PublishSummary) -> Result<String, serde_json::Error> {
    let document = PublishDocument::from_summary(summary);
    serde_json::to_string(&Versioned::new(&document))
}
