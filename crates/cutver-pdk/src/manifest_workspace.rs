use serde::{Deserialize, Serialize};

/// Dependency edge classification reported by a manifest adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ManifestDependencyKind {
    Normal,
    Build,
    Dev,
}

impl ManifestDependencyKind {
    /// Returns the canonical wire string for this dependency kind.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Build => "build",
            Self::Dev => "dev",
        }
    }
}

/// One declared dependency edge extracted from a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ManifestDependency {
    /// Target package identifier declared by the dependency entry.
    pub name: String,
    /// Version requirement string, if declared explicitly in the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    /// Dependency edge kind (`normal`, `build`, or `dev`).
    pub kind: ManifestDependencyKind,
    /// Whether the dependency is optional.
    #[serde(default)]
    pub optional: bool,
    /// Optional local filesystem path declared alongside the dependency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// One resolved package entry extracted from a workspace lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ManifestLockfileEntry {
    /// Package identifier recorded in the lockfile.
    pub package: String,
    /// Version string recorded in the lockfile.
    pub version: String,
    /// True when the entry refers to a local workspace member rather than an external registry.
    pub local: bool,
}

/// Request payload sent to a plugin for reading a manifest's declared dependencies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ManifestReadDependenciesRequest {
    /// Workspace-relative path to the manifest file (strictly normalized forward slashes).
    pub path: String,
    /// Raw content of the manifest file.
    pub content: String,
}

/// Response payload returned by a plugin after reading a manifest's dependencies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ManifestReadDependenciesResponse {
    /// Declared package identifier of the manifest, if the manifest defines one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_id: Option<String>,
    /// Dependencies declared by the manifest.
    #[serde(default)]
    pub dependencies: Vec<ManifestDependency>,
}

/// Request payload sent to a plugin for rewriting one dependency requirement in a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ManifestWriteDependencyRequest {
    /// Workspace-relative path to the manifest file (strictly normalized forward slashes).
    pub path: String,
    /// Raw content of the original manifest file.
    pub content: String,
    /// Target dependency package identifier to rewrite.
    pub dependency: String,
    /// Dependency edge kind (`normal`, `build`, or `dev`).
    pub kind: ManifestDependencyKind,
    /// Existing version requirement string before the rewrite.
    pub current_requirement: String,
    /// Replacement version requirement string to write.
    pub next_requirement: String,
}

/// Response payload returned by a plugin after rewriting a dependency requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ManifestWriteDependencyResponse {
    /// Updated manifest content with surgical edits preserved.
    pub content: String,
}

/// Request payload sent to a plugin for reading local package entries from a lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ManifestReadLockfileRequest {
    /// Workspace-relative path to the lockfile (strictly normalized forward slashes).
    pub path: String,
    /// Raw content of the lockfile.
    pub content: String,
}

/// Response payload returned by a plugin after reading a lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ManifestReadLockfileResponse {
    /// Entries recorded in the lockfile.
    #[serde(default)]
    pub entries: Vec<ManifestLockfileEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_workspace_dto_roundtrip() {
        let deps_req = ManifestReadDependenciesRequest {
            path: "packages/app/package.json".to_string(),
            content: "{\"name\":\"app\"}\n".to_string(),
        };
        let deps_json = serde_json::to_string(&deps_req).unwrap();
        assert_eq!(
            serde_json::from_str::<ManifestReadDependenciesRequest>(&deps_json).unwrap(),
            deps_req
        );

        let deps_res = ManifestReadDependenciesResponse {
            package_id: Some("app".to_string()),
            dependencies: vec![ManifestDependency {
                name: "core".to_string(),
                requirement: Some("^1.2.0".to_string()),
                kind: ManifestDependencyKind::Normal,
                optional: false,
                path: Some("../core".to_string()),
            }],
        };
        let deps_res_json = serde_json::to_string(&deps_res).unwrap();
        assert_eq!(
            serde_json::from_str::<ManifestReadDependenciesResponse>(&deps_res_json).unwrap(),
            deps_res
        );

        let write_req = ManifestWriteDependencyRequest {
            path: "packages/app/package.json".to_string(),
            content: "{}\n".to_string(),
            dependency: "core".to_string(),
            kind: ManifestDependencyKind::Dev,
            current_requirement: "^1.2.0".to_string(),
            next_requirement: "^1.3.0".to_string(),
        };
        let write_json = serde_json::to_string(&write_req).unwrap();
        assert_eq!(
            serde_json::from_str::<ManifestWriteDependencyRequest>(&write_json).unwrap(),
            write_req
        );

        let write_res = ManifestWriteDependencyResponse {
            content: "{\"devDependencies\":{\"core\":\"^1.3.0\"}}\n".to_string(),
        };
        let write_res_json = serde_json::to_string(&write_res).unwrap();
        assert_eq!(
            serde_json::from_str::<ManifestWriteDependencyResponse>(&write_res_json).unwrap(),
            write_res
        );

        let lock_req = ManifestReadLockfileRequest {
            path: "custom.lock".to_string(),
            content: "[]\n".to_string(),
        };
        let lock_json = serde_json::to_string(&lock_req).unwrap();
        assert_eq!(
            serde_json::from_str::<ManifestReadLockfileRequest>(&lock_json).unwrap(),
            lock_req
        );

        let lock_res = ManifestReadLockfileResponse {
            entries: vec![ManifestLockfileEntry {
                package: "app".to_string(),
                version: "1.2.3".to_string(),
                local: true,
            }],
        };
        let lock_res_json = serde_json::to_string(&lock_res).unwrap();
        assert_eq!(
            serde_json::from_str::<ManifestReadLockfileResponse>(&lock_res_json).unwrap(),
            lock_res
        );
    }

    #[test]
    fn test_manifest_dependency_omits_absent_optional_fields() {
        let dep = ManifestDependency {
            name: "core".to_string(),
            requirement: None,
            kind: ManifestDependencyKind::Build,
            optional: false,
            path: None,
        };
        let json = serde_json::to_string(&dep).unwrap();
        assert_eq!(json, r#"{"name":"core","kind":"build","optional":false}"#);
    }
}
