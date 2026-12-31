//! Wire DTOs for the typed, resumable `publish.v1` capability (ADR-0016).

use serde::{Deserialize, Serialize};

/// Typed outcome status reported by a `publish.v1` registry publisher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PublishStatus {
    /// The artifact was uploaded and published to the target registry.
    Published,
    /// The exact `(package, version)` already existed on the target registry.
    AlreadyPublished,
    /// Local verification or packaging dry run succeeded without uploading.
    DryRunOk,
}

impl PublishStatus {
    /// Returns the canonical wire identifier.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::AlreadyPublished => "already_published",
            Self::DryRunOk => "dry_run_ok",
        }
    }
}

/// Request payload for `publish.v1` `verify`, `dry_run`, and `publish`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PublishPluginRequest {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Optional package identifier for multi-package workspace releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Release version string without tag prefix.
    pub version: String,
    /// Git tag name associated with the release.
    pub tag_name: String,
    /// Commit SHA referenced by the release tag.
    pub commit_sha: String,
    /// True when the operation must not mutate the remote registry.
    pub dry_run: bool,
    /// Optional local artifact path to verify or upload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_path: Option<String>,
}

/// Response receipt payload for `publish.v1` `verify`, `dry_run`, and `publish`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PublishPluginResponse {
    /// Target registry identifier (for example `crates.io`, `npm`, `pypi`, `oci`).
    pub registry: String,
    /// Published package identifier.
    pub package: String,
    /// Published package version string.
    pub version: String,
    /// Typed publication outcome status.
    pub status: PublishStatus,
    /// Optional content digest of the verified or published artifact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_digest: Option<String>,
    /// Optional canonical registry URL for the published package version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_dtos_roundtrip_and_omit_optional_nones() {
        let req = PublishPluginRequest {
            root_dir: "/workspace".to_string(),
            package: Some("cutver-core".to_string()),
            version: "0.10.0".to_string(),
            tag_name: "cutver-core-v0.10.0".to_string(),
            commit_sha: "abcdef0".to_string(),
            dry_run: false,
            artifact_path: None,
        };
        let encoded = serde_json::to_string(&req).unwrap();
        assert!(!encoded.contains("\"artifact_path\""));
        assert_eq!(serde_json::from_str::<PublishPluginRequest>(&encoded).unwrap(), req);

        let resp = PublishPluginResponse {
            registry: "crates.io".to_string(),
            package: "cutver-core".to_string(),
            version: "0.10.0".to_string(),
            status: PublishStatus::AlreadyPublished,
            artifact_digest: None,
            url: Some("https://crates.io/crates/cutver-core/0.10.0".to_string()),
        };
        let resp_json = serde_json::to_string(&resp).unwrap();
        assert!(!resp_json.contains("\"artifact_digest\""));
        assert!(resp_json.contains("\"status\":\"already_published\""));
        assert_eq!(serde_json::from_str::<PublishPluginResponse>(&resp_json).unwrap(), resp);
    }
}
