use serde::{Deserialize, Serialize};

/// Behavior when an uploaded release asset already exists with the same name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ForgeAssetConflictMode {
    /// Replace the existing remote release asset with the new upload.
    #[default]
    Replace,
    /// Skip uploading when an asset with the same name already exists.
    Skip,
}

/// Request payload for `forge.v1` `upsert_release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeUpsertReleaseRequest {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version string without tag prefix.
    pub version: String,
    /// Git release tag name on the remote forge.
    pub tag_name: String,
    /// Commit SHA targeted by the release.
    pub commit_sha: String,
    /// Optional release title overriding the forge plugin default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Optional Markdown release notes body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Optional flag indicating whether the release should be saved as a draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<bool>,
    /// Whether the release is marked as a prerelease on the forge.
    pub prerelease: bool,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
}

/// Response payload for `forge.v1` `upsert_release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ForgeUpsertReleaseResponse {
    /// Remote forge release identifier, when created or found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
    /// Canonical web URL of the release on the forge, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    /// True when the operation created a new release instead of updating an existing one.
    pub created: bool,
    /// True when the remote release state changed.
    pub changed: bool,
    /// True when the plugin ran in dry-run mode without mutating the forge.
    pub dry_run: bool,
}

/// Request payload for `forge.v1` `sync_notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeSyncNotesRequest {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Release version string without tag prefix.
    pub version: String,
    /// Existing Git release tag whose notes are synchronized.
    pub tag_name: String,
    /// Commit SHA referenced by the existing release tag.
    pub commit_sha: String,
    /// Non-empty Markdown release notes body to apply remotely.
    pub notes: String,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
    /// Optional path or label identifying where the notes originated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Response payload for `forge.v1` `sync_notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ForgeSyncNotesResponse {
    /// Remote forge release identifier, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
    /// Canonical web URL of the release on the forge, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    /// True when the remote release notes were modified.
    pub changed: bool,
    /// True when the plugin ran in dry-run mode without mutating the forge.
    pub dry_run: bool,
}

/// Request payload for `forge.v1` `upload_asset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeUploadAssetRequest {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Existing Git release tag receiving the asset.
    pub tag_name: String,
    /// Workspace-relative or explicit local path to the asset file.
    pub path: String,
    /// Target filename for the uploaded release asset.
    pub name: String,
    /// Expected SHA-256 hex digest (64 hexadecimal characters) of the asset bytes.
    pub sha256: String,
    /// Conflict handling policy when an asset with the same name already exists.
    pub mode: ForgeAssetConflictMode,
    /// Whether this is a simulation run (`--dry-run`).
    pub dry_run: bool,
}

/// Response payload for `forge.v1` `upload_asset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ForgeUploadAssetResponse {
    /// Remote forge asset identifier, when uploaded or already present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    /// Canonical download URL for the uploaded asset, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_url: Option<String>,
    /// True when the asset bytes were uploaded to the forge (mutually exclusive with `skipped`).
    pub uploaded: bool,
    /// True when the upload was skipped due to conflict policy (mutually exclusive with `uploaded`).
    pub skipped: bool,
    /// True when the plugin ran in dry-run mode without mutating the forge.
    pub dry_run: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_dtos_roundtrip_and_omit_none_optionals() {
        let upsert = ForgeUpsertReleaseRequest {
            root_dir: "/workspace".to_string(),
            version: "1.2.0".to_string(),
            tag_name: "v1.2.0".to_string(),
            commit_sha: "abc1234".to_string(),
            title: None,
            notes: None,
            draft: Some(true),
            prerelease: false,
            dry_run: true,
        };
        let encoded = serde_json::to_string(&upsert).unwrap();
        assert!(!encoded.contains("\"title\""));
        assert!(!encoded.contains("\"notes\""));
        assert_eq!(
            serde_json::from_str::<ForgeUpsertReleaseRequest>(&encoded).unwrap(),
            upsert
        );

        let sync = ForgeSyncNotesRequest {
            root_dir: "/workspace".to_string(),
            version: "1.2.0".to_string(),
            tag_name: "v1.2.0".to_string(),
            commit_sha: "abc1234".to_string(),
            notes: "## 1.2.0\n\n- Fixed bug.".to_string(),
            dry_run: false,
            source: Some(".github/releases/v1.2.0.md".to_string()),
        };
        let sync_json = serde_json::to_string(&sync).unwrap();
        assert_eq!(serde_json::from_str::<ForgeSyncNotesRequest>(&sync_json).unwrap(), sync);

        let upload = ForgeUploadAssetRequest {
            root_dir: "/workspace".to_string(),
            tag_name: "v1.2.0".to_string(),
            path: "dist/app.tar.gz".to_string(),
            name: "app.tar.gz".to_string(),
            sha256: "0".repeat(64),
            mode: ForgeAssetConflictMode::Skip,
            dry_run: false,
        };
        let upload_json = serde_json::to_string(&upload).unwrap();
        assert!(upload_json.contains("\"mode\":\"skip\""));
        assert_eq!(
            serde_json::from_str::<ForgeUploadAssetRequest>(&upload_json).unwrap(),
            upload
        );
    }
}
