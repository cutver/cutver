use serde::{Deserialize, Serialize};

/// Behavior when an uploaded release asset already exists with the same name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ForgeAssetConflictMode {
    #[default]
    Replace,
    Skip,
}

/// Request payload for `forge.v1` `upsert_release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeUpsertReleaseRequest {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<bool>,
    pub prerelease: bool,
    pub dry_run: bool,
}

/// Response payload for `forge.v1` `upsert_release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeUpsertReleaseResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    pub created: bool,
    pub changed: bool,
    pub dry_run: bool,
}

/// Request payload for `forge.v1` `sync_notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeSyncNotesRequest {
    pub root_dir: String,
    pub version: String,
    pub tag_name: String,
    pub commit_sha: String,
    pub notes: String,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Response payload for `forge.v1` `sync_notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeSyncNotesResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    pub changed: bool,
    pub dry_run: bool,
}

/// Request payload for `forge.v1` `upload_asset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeUploadAssetRequest {
    pub root_dir: String,
    pub tag_name: String,
    pub path: String,
    pub name: String,
    pub sha256: String,
    pub mode: ForgeAssetConflictMode,
    pub dry_run: bool,
}

/// Response payload for `forge.v1` `upload_asset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ForgeUploadAssetResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_url: Option<String>,
    pub uploaded: bool,
    pub skipped: bool,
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
