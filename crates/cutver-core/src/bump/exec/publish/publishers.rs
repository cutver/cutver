//! Typed, resumable `publish.v1` publisher execution in the closing phase (ADR-0016).

use crate::bump::Error;
use crate::plugin::dto::{PublishPluginRequest, PublishStatus};

use super::{Phase, PublicationScope, resume};

/// Typed receipt recorded for one `publish.v1` publisher plugin execution.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PublishPluginReceipt {
    pub plugin: String,
    pub registry: String,
    pub package: String,
    pub version: String,
    pub status: PublishStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub resumed_skip: bool,
}

/// Runs all registered `publish.v1` plugins after `[publish] commands` and before `on_post_release`.
pub(super) fn run(scope: &PublicationScope<'_>) -> Result<Vec<PublishPluginReceipt>, Error> {
    let plugins = scope.plugin_manager.publish_plugins();
    if plugins.is_empty() {
        return Ok(Vec::new());
    }
    let mut receipts = Vec::with_capacity(plugins.len());
    for plugin_name in plugins {
        if matches!(scope.phase, Phase::Resuming)
            && resume::is_plugin_publisher_attested(scope.config, scope.commit, plugin_name.as_str(), scope.package)?
        {
            receipts.push(PublishPluginReceipt {
                plugin: plugin_name.to_string(),
                registry: String::new(),
                package: scope.package.unwrap_or("").to_string(),
                version: scope.version.to_string(),
                status: PublishStatus::AlreadyPublished,
                artifact_digest: None,
                url: None,
                resumed_skip: true,
            });
            continue;
        }
        let req = PublishPluginRequest {
            root_dir: scope.repo.to_string_lossy().replace('\\', "/"),
            package: scope.package.map(str::to_string),
            version: scope.version.to_string(),
            tag_name: scope.tag.to_string(),
            commit_sha: scope.commit.to_string(),
            dry_run: scope.dry_run,
            artifact_path: None,
        };
        let map_err = |source| {
            if scope.dry_run {
                Error::Plugin(source)
            } else {
                Error::PostReleasePlugin {
                    plugin: plugin_name.to_string(),
                    tag: scope.tag.to_string(),
                    commit: scope.commit.to_string(),
                    source: Box::new(source),
                }
            }
        };
        scope
            .plugin_manager
            .dispatch_publish_verify(plugin_name, &req)
            .map_err(map_err)?;
        let response = if scope.dry_run {
            scope
                .plugin_manager
                .dispatch_publish_dry_run(plugin_name, &req)
                .map_err(map_err)?
        } else {
            let published = scope
                .plugin_manager
                .dispatch_publish_execute(plugin_name, &req)
                .map_err(map_err)?;
            if matches!(
                published.status,
                PublishStatus::Published | PublishStatus::AlreadyPublished
            ) {
                resume::record_plugin_publisher(scope.config, scope.commit, plugin_name.as_str(), scope.package)?;
            }
            published
        };
        receipts.push(PublishPluginReceipt {
            plugin: plugin_name.to_string(),
            registry: response.registry,
            package: response.package,
            version: response.version,
            status: response.status,
            artifact_digest: response.artifact_digest,
            url: response.url,
            resumed_skip: false,
        });
    }
    Ok(receipts)
}
