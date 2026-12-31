use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use thiserror::Error;

/// The wire-level capability and operation domains are owned by `cutver-pdk` and
/// re-exported here so every existing `crate::plugin::types::*` caller keeps
/// resolving against the same path.
pub use cutver_pdk::{Capability, ParseCapabilityError, ParsePluginOperationError, PluginOperation};

/// Error returned when validating a `PluginName`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PluginNameError {
    #[error("plugin name cannot be empty")]
    Empty,
    #[error("invalid plugin name '{name}': only ASCII alphanumeric characters, hyphens, and underscores are allowed")]
    InvalidCharacters { name: String },
}

/// Validated plugin name newtype ensuring ASCII alphanumeric, hyphens, and underscores, non-empty.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PluginName(String);

impl PluginName {
    /// Creates a validated `PluginName`.
    pub fn new(name: impl Into<String>) -> Result<Self, PluginNameError> {
        let s = name.into();
        Self::validate(&s)?;
        Ok(Self(s))
    }

    /// Validates the plugin name format.
    fn validate(s: &str) -> Result<(), PluginNameError> {
        if s.is_empty() {
            return Err(PluginNameError::Empty);
        }
        let is_valid = s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !is_valid {
            return Err(PluginNameError::InvalidCharacters { name: s.to_string() });
        }
        Ok(())
    }

    /// Returns a string slice representing the plugin name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for PluginName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for PluginName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for PluginName {
    type Err = PluginNameError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for PluginName {
    type Error = PluginNameError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<PluginName> for String {
    fn from(name: PluginName) -> Self {
        name.0
    }
}

/// A dispatchable plugin call. Capability and operation are coupled by construction.
///
/// This stays in the core on purpose: coupling a capability to an operation for
/// host dispatch is a host convenience, not part of the plugin wire contract, so
/// it is deliberately kept out of `cutver-pdk`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginCall {
    ManifestRead,
    ManifestWrite,
    ManifestReadDependencies,
    ManifestWriteDependencyRequirement,
    ManifestReadLockfile,
    PreBump,
    PostBump,
    PostCommit,
    PrePublish,
    PostTag,
    PostPush,
    PostRelease,
    PrePromote,
    PostPromote,
    PostNotesSync,
    Rollback,
    PublishFailed,
    ChangelogRender,
    VersioningCompute,
    ForgeUpsertRelease,
    ForgeSyncNotes,
    ForgeUploadAsset,
    CheckInspect,
    PublishVerify,
    PublishDryRun,
    PublishExecute,
}

impl PluginCall {
    /// Returns the capability this call targets.
    pub const fn capability(self) -> Capability {
        match self {
            Self::ManifestRead
            | Self::ManifestWrite
            | Self::ManifestReadDependencies
            | Self::ManifestWriteDependencyRequirement
            | Self::ManifestReadLockfile => Capability::ManifestV1,
            Self::PreBump
            | Self::PostBump
            | Self::PostCommit
            | Self::PrePublish
            | Self::PostTag
            | Self::PostPush
            | Self::PostRelease
            | Self::PrePromote
            | Self::PostPromote
            | Self::PostNotesSync
            | Self::Rollback
            | Self::PublishFailed => Capability::LifecycleV1,
            Self::ChangelogRender => Capability::ChangelogV1,
            Self::VersioningCompute => Capability::VersioningV1,
            Self::ForgeUpsertRelease | Self::ForgeSyncNotes | Self::ForgeUploadAsset => Capability::ForgeV1,
            Self::CheckInspect => Capability::CheckV1,
            Self::PublishVerify | Self::PublishDryRun | Self::PublishExecute => Capability::PublishV1,
        }
    }

    /// Returns the operation this call performs.
    pub const fn operation(self) -> PluginOperation {
        match self {
            Self::ManifestRead => PluginOperation::Read,
            Self::ManifestWrite => PluginOperation::Write,
            Self::ManifestReadDependencies => PluginOperation::ReadDependencies,
            Self::ManifestWriteDependencyRequirement => PluginOperation::WriteDependencyRequirement,
            Self::ManifestReadLockfile => PluginOperation::ReadLockfile,
            Self::PreBump => PluginOperation::OnPreBump,
            Self::PostBump => PluginOperation::OnPostBump,
            Self::PostCommit => PluginOperation::OnPostCommit,
            Self::PrePublish => PluginOperation::OnPrePublish,
            Self::PostTag => PluginOperation::OnPostTag,
            Self::PostPush => PluginOperation::OnPostPush,
            Self::PostRelease => PluginOperation::OnPostRelease,
            Self::PrePromote => PluginOperation::OnPrePromote,
            Self::PostPromote => PluginOperation::OnPostPromote,
            Self::PostNotesSync => PluginOperation::OnPostNotesSync,
            Self::Rollback => PluginOperation::OnRollback,
            Self::PublishFailed => PluginOperation::OnPublishFailed,
            Self::ChangelogRender => PluginOperation::Render,
            Self::VersioningCompute => PluginOperation::Compute,
            Self::ForgeUpsertRelease => PluginOperation::UpsertRelease,
            Self::ForgeSyncNotes => PluginOperation::SyncNotes,
            Self::ForgeUploadAsset => PluginOperation::UploadAsset,
            Self::CheckInspect => PluginOperation::Inspect,
            Self::PublishVerify => PluginOperation::Verify,
            Self::PublishDryRun => PluginOperation::DryRun,
            Self::PublishExecute => PluginOperation::Publish,
        }
    }
}

/// Projects a host dispatch call onto the wire-level `(capability, operation)`
/// pair, letting `PluginInvocation::new` build the envelope without the PDK
/// depending on this host-only enum.
impl From<PluginCall> for (Capability, PluginOperation) {
    fn from(call: PluginCall) -> Self {
        (call.capability(), call.operation())
    }
}

/// Plugin runtime kind: WebAssembly or native system process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeKind {
    Wasm,
    Process,
}

impl RuntimeKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Wasm => "wasm",
            Self::Process => "process",
        }
    }
}

impl fmt::Display for RuntimeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One `permissions.filesystem` entry as resolution left it (#268 S3, S5).
///
/// Resolution used to overwrite the declared spelling with the guest path, so the three values that
/// describe one grant could not be read together anywhere: `declared` was destroyed, `resolved` was
/// the only survivor, and the canonical host directory existed only as a local in the WASM driver and
/// in the `ConfigError::GrantOutsideWorkspace` variant. `config::discovery` fills one record per entry
/// now, and `cutver doctor` renders them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesystemGrant {
    /// The spelling `cutver.toml` declared, exactly as written.
    pub declared: String,
    /// The guest path the plugin mounts: `declared` resolved against the workspace root, forward
    /// slashed and lexically normalized. This is also what `filesystem` carries.
    pub resolved: String,
    /// The canonical host directory behind `resolved`, which is the directory the sandbox really
    /// opens. `None` when it cannot be canonicalized — a grant naming a directory that does not
    /// exist yet has no canonical host path, which is a third answer, not a failure.
    pub canonical: Option<String>,
}

/// Sandboxed permissions configuration for WASM plugins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionsConfig {
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default)]
    pub filesystem: Vec<String>,
    /// One record per `filesystem` entry, in declaration order, filled by `config::discovery`.
    ///
    /// Not a key of `cutver.toml` and not part of the wire form: a `PermissionsConfig` that was only
    /// parsed carries no records, and a driver built from one of those canonicalizes its own host
    /// paths, exactly as it did before this field existed.
    #[serde(skip)]
    pub filesystem_grants: Vec<FilesystemGrant>,
}

/// Plugin declaration parsed from `cutver.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginConfig {
    pub runtime: RuntimeKind,
    pub source: Option<String>,
    pub hash: Option<String>,
    pub command: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub operations: Vec<PluginOperation>,
    #[serde(default)]
    pub lockfiles: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub phases: Vec<String>,
    #[serde(default)]
    pub advisory: bool,
    #[serde(default)]
    pub manifest_match: Vec<String>,
    #[serde(default)]
    pub permissions: PermissionsConfig,
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    pub config: Option<toml::Table>,
}

impl PluginConfig {
    /// Returns `true` when the plugin explicitly opted into `operation`.
    pub fn supports_operation(&self, operation: PluginOperation) -> bool {
        self.operations.contains(&operation)
    }
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            runtime: RuntimeKind::Wasm,
            source: None,
            hash: None,
            command: None,
            capabilities: Vec::new(),
            operations: Vec::new(),
            lockfiles: Vec::new(),
            events: Vec::new(),
            phases: Vec::new(),
            advisory: false,
            manifest_match: Vec::new(),
            permissions: PermissionsConfig::default(),
            timeout_seconds: None,
            config: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_name_valid() {
        let name = PluginName::new("helm-adapter_v1").unwrap();
        assert_eq!(name.as_str(), "helm-adapter_v1");
        assert_eq!(name.to_string(), "helm-adapter_v1");
    }

    #[test]
    fn test_plugin_name_empty_fails() {
        let err = PluginName::new("").unwrap_err();
        assert_eq!(err, PluginNameError::Empty);
    }

    #[test]
    fn test_plugin_name_invalid_chars_fails() {
        let err = PluginName::new("helm/adapter").unwrap_err();
        assert_eq!(
            err,
            PluginNameError::InvalidCharacters {
                name: "helm/adapter".to_string()
            }
        );
    }

    #[test]
    fn test_plugin_call_couples_capability_and_operation() {
        assert_eq!(PluginCall::ManifestRead.capability(), Capability::ManifestV1);
        assert_eq!(PluginCall::ManifestRead.operation(), PluginOperation::Read);
        assert_eq!(PluginCall::PreBump.capability(), Capability::LifecycleV1);
        assert_eq!(PluginCall::PreBump.operation(), PluginOperation::OnPreBump);
        assert_eq!(PluginCall::ChangelogRender.capability(), Capability::ChangelogV1);
        assert_eq!(PluginCall::ChangelogRender.operation(), PluginOperation::Render);
        assert_eq!(PluginCall::VersioningCompute.capability(), Capability::VersioningV1);
        assert_eq!(PluginCall::VersioningCompute.operation(), PluginOperation::Compute);
        assert_eq!(PluginCall::ForgeSyncNotes.capability(), Capability::ForgeV1);
        assert_eq!(PluginCall::ForgeSyncNotes.operation(), PluginOperation::SyncNotes);
        assert_eq!(
            PluginCall::ForgeUpsertRelease.operation(),
            PluginOperation::UpsertRelease
        );
        assert_eq!(PluginCall::ForgeUploadAsset.operation(), PluginOperation::UploadAsset);
    }

    #[test]
    fn test_plugin_call_projects_onto_the_wire_pair() {
        assert_eq!(
            <(Capability, PluginOperation)>::from(PluginCall::ChangelogRender),
            (Capability::ChangelogV1, PluginOperation::Render)
        );
    }

    #[test]
    fn test_runtime_kind_serde() {
        let wasm: RuntimeKind = serde_json::from_str("\"wasm\"").unwrap();
        assert_eq!(wasm, RuntimeKind::Wasm);
        let process: RuntimeKind = serde_json::from_str("\"process\"").unwrap();
        assert_eq!(process, RuntimeKind::Process);
    }

    #[test]
    fn test_plugin_config_toml_deserialize() {
        let toml_str = r#"
            runtime = "process"
            command = "./scripts/helm-version-adapter.sh"
            capabilities = ["manifest.v1"]
            manifest_match = ["Chart.yaml"]
            timeout_seconds = 10
        "#;
        let config: PluginConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.runtime, RuntimeKind::Process);
        assert_eq!(config.command.as_deref(), Some("./scripts/helm-version-adapter.sh"));
        assert_eq!(config.capabilities, vec![Capability::ManifestV1]);
        assert_eq!(config.manifest_match, vec!["Chart.yaml"]);
        assert_eq!(config.timeout_seconds, Some(10));
    }
}
