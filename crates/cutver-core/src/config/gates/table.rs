//! The `[gates]` table: where attestations live, required gates, and optional `[gates.trust]` policy.

use std::path::Path;

use serde::Deserialize;
use toml_edit::{Item, Value};

use super::super::validation::keys::{GATES_KEYS, GATES_TRUST_KEYS};
use super::name::GateName;
use crate::config::types::ConfigError;

/// Where attestations live when `[gates] dir` is not declared.
pub const DEFAULT_DIR: &str = ".cutver/attestations";

/// The `[gates]` table, exactly as `cutver.toml` spells it.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Gates {
    /// Workspace-relative directory holding one JSON object per gate.
    #[serde(default = "default_dir")]
    pub dir: String,
    /// Gates a release requires an attestation for, in the order `cutver plan` reports them.
    #[serde(default)]
    pub require: Vec<GateName>,
    /// Optional cryptographic trust policy enforcing verified signatures (ADR-0021).
    #[serde(default)]
    pub trust: Option<GatesTrust>,
}

/// Declarative trust-root policy under `[gates.trust]` (ADR-0021).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct GatesTrust {
    /// Whether required gate attestations must carry a valid signature (default `true`).
    #[serde(default = "default_true")]
    pub require_signed: bool,
    /// Optional OIDC issuer URL for keyless Sigstore verification.
    #[serde(default)]
    pub issuer: Option<String>,
    /// Optional reusable-workflow identity (`job_workflow_ref`) for keyless Sigstore verification.
    #[serde(default)]
    pub workflow_ref: Option<String>,
    /// Trusted offline public keys (`ed25519:<base64>`, base64, or 64-char hex).
    #[serde(default)]
    pub public_keys: Vec<String>,
    /// Optional maximum age in seconds between attestation `timestamp` and verification time.
    #[serde(default)]
    pub max_age_seconds: Option<u64>,
    /// Optional workspace-relative path to a custom trust-root bundle.
    #[serde(default)]
    pub trust_root_path: Option<String>,
}

fn default_dir() -> String {
    DEFAULT_DIR.to_string()
}

fn default_true() -> bool {
    true
}

impl Default for Gates {
    fn default() -> Self {
        Self {
            dir: default_dir(),
            require: Vec::new(),
            trust: None,
        }
    }
}

impl Gates {
    /// Accepts only a workspace-relative directory that stays inside the workspace, and validates
    /// `[gates.trust]` when declared.
    pub(crate) fn validate(&self) -> Result<(), ConfigError> {
        let dir = self.dir.as_str();
        let invalid = |reason: &str| {
            Err(ConfigError::GatesDirInvalid {
                dir: dir.to_string(),
                reason: reason.to_string(),
            })
        };
        if dir.trim().is_empty() {
            return invalid("it is empty");
        }
        if !is_exemptible(Path::new(dir)) {
            return invalid("it must start with a directory name: no root, no drive, no `.`, no `..`");
        }
        if let Some(trust) = &self.trust {
            trust.validate()?;
        }
        Ok(())
    }
}

impl GatesTrust {
    fn validate(&self) -> Result<(), ConfigError> {
        if self.max_age_seconds == Some(0) {
            return Err(ConfigError::GatesDirInvalid {
                dir: "[gates.trust] max_age_seconds".to_string(),
                reason: "must be greater than 0".to_string(),
            });
        }
        if self.public_keys.iter().any(|k| k.trim().is_empty()) {
            return Err(ConfigError::GatesDirInvalid {
                dir: "[gates.trust] public_keys".to_string(),
                reason: "entries must not be empty".to_string(),
            });
        }
        if let Some(path) = self.trust_root_path.as_deref()
            && !is_exemptible(Path::new(path))
        {
            return Err(ConfigError::GatesDirInvalid {
                dir: path.to_string(),
                reason: "trust_root_path must be workspace-relative without root, drive, `.`, or `..`".to_string(),
            });
        }
        Ok(())
    }
}

/// Validates unknown keys inside `[gates]` and nested `[gates.trust]`.
pub(crate) fn check(item: &Item) -> Result<(), ConfigError> {
    let entries: Vec<(&str, Option<&Item>, Option<&Value>)> = match item {
        Item::Table(table) => table.iter().map(|(k, v)| (k, Some(v), v.as_value())).collect(),
        Item::Value(Value::InlineTable(table)) => table.iter().map(|(k, v)| (k, None, Some(v))).collect(),
        _ => return Ok(()),
    };
    for (key, sub_item, sub_val) in entries {
        if !GATES_KEYS.contains(&key) {
            return Err(ConfigError::UnknownKey {
                table: "gates".to_string(),
                key: key.to_string(),
            });
        }
        if key == "trust" {
            check_trust(sub_item, sub_val)?;
        }
    }
    Ok(())
}

fn check_trust(sub_item: Option<&Item>, sub_val: Option<&Value>) -> Result<(), ConfigError> {
    let keys: Vec<&str> = match (sub_item, sub_val) {
        (Some(Item::Table(table)), _) => table.iter().map(|(k, _)| k).collect(),
        (_, Some(Value::InlineTable(table))) => table.iter().map(|(k, _)| k).collect(),
        _ => return Ok(()),
    };
    if let Some(unknown) = keys.into_iter().find(|k| !GATES_TRUST_KEYS.contains(k)) {
        return Err(ConfigError::UnknownKey {
            table: "gates.trust".to_string(),
            key: unknown.to_string(),
        });
    }
    Ok(())
}

/// Whether a declared path may be exempted or trusted as workspace-relative without escaping.
pub(crate) fn is_exemptible(declared: &Path) -> bool {
    let mut components = declared.components();
    let Some(first) = components.next() else {
        return false;
    };
    if !matches!(first, std::path::Component::Normal(_)) {
        return false;
    }
    !declared
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
}
