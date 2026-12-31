//! Hexagonal remote release forge and package publisher ports (ADR-0023).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Input payload for creating or updating a forge release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeReleaseRequest {
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub draft: bool,
    pub prerelease: bool,
}

/// Result returned after creating or updating a forge release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeReleaseResult {
    pub url: String,
    pub created: bool,
}

/// Boundary unifying `forge.v1` plugins and optional native forge adapters.
pub trait ForgePort: Send + Sync {
    /// Publishes or updates the requested release on the remote forge.
    fn publish_release(&self, request: &ForgeReleaseRequest) -> Result<ForgeReleaseResult, String>;
}

/// Input payload for publishing a package artifact to a registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishArtifactRequest {
    pub package: Option<String>,
    pub version: String,
    pub dry_run: bool,
}

/// Result returned after invoking a package publisher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishArtifactResult {
    pub published: bool,
    pub detail: String,
}

/// Boundary unifying `publish.v1` plugins, registry adapters, and command publishers.
pub trait PublisherPort: Send + Sync {
    /// Publishes the requested artifact or validates it in dry-run mode.
    fn publish_artifact(&self, request: &PublishArtifactRequest) -> Result<PublishArtifactResult, String>;
}

/// Fail-closed default forge adapter used when no forge integration is configured.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnconfiguredForgePort;

impl ForgePort for UnconfiguredForgePort {
    fn publish_release(&self, request: &ForgeReleaseRequest) -> Result<ForgeReleaseResult, String> {
        Err(format!(
            "no forge adapter is configured to publish release '{}'",
            request.tag
        ))
    }
}

/// Fail-closed default publisher adapter used when no registry integration is configured.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnconfiguredPublisherPort;

impl PublisherPort for UnconfiguredPublisherPort {
    fn publish_artifact(&self, request: &PublishArtifactRequest) -> Result<PublishArtifactResult, String> {
        Err(format!(
            "no publisher adapter is configured to publish version '{}'",
            request.version
        ))
    }
}
