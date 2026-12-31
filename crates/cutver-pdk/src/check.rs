//! Wire DTOs for the read-only `check.v1` capability (ADR-0015).

use serde::{Deserialize, Serialize};

/// Typed outcome status for a `check.v1` inspection or finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// The check passed with no drift or error.
    Ok,
    /// The check detected policy or workspace drift.
    Drift,
    /// The check failed to evaluate cleanly.
    Error,
    /// The check was skipped for this invocation.
    Skipped,
}

impl CheckStatus {
    /// Returns the canonical wire identifier.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Drift => "drift",
            Self::Error => "error",
            Self::Skipped => "skipped",
        }
    }
}

/// Phase in which a `check.v1` plugin is invoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CheckPhase {
    /// Read-only `cutver doctor` diagnostics.
    Doctor,
    /// Read-only `cutver release plan` preview.
    Plan,
    /// Phase 1 pre-bump guard before any mutation transaction opens.
    PreBump,
}

impl CheckPhase {
    /// Returns the canonical wire identifier.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Doctor => "doctor",
            Self::Plan => "plan",
            Self::PreBump => "pre_bump",
        }
    }
}

/// Request payload for `check.v1` `inspect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CheckInspectRequest {
    /// Workspace root directory path.
    pub root_dir: String,
    /// Version being inspected without tag prefix.
    pub version: String,
    /// Git tag name associated with the release version.
    pub tag_name: String,
    /// Release channel name (for example `stable`, `beta`, `rc`).
    pub channel: String,
    /// Execution phase invoking the check.
    pub phase: CheckPhase,
    /// True when the invocation performs no mutations.
    pub dry_run: bool,
    /// Repository-relative forward-slash file paths relevant to the inspection.
    #[serde(default)]
    pub files: Vec<String>,
}

/// One structured diagnostic finding emitted by a `check.v1` plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CheckFinding {
    /// Typed status for this individual finding.
    pub status: CheckStatus,
    /// Stable plugin-scoped finding identifier.
    pub code: String,
    /// Human-readable description of what failed and why.
    pub message: String,
    /// Optional repository-relative forward-slash path linked to the finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_path: Option<String>,
    /// Optional actionable next step to resolve the finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

/// Optional gate verdict emitted by a `check.v1` plugin for host-owned attestation auditability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CheckGateVerdict {
    /// Gate identifier evaluated by the check.
    pub gate: String,
    /// Verdict conclusion reported by the plugin (for example `success` or `failure`).
    pub conclusion: String,
    /// Optional rationale accompanying the verdict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Response payload for `check.v1` `inspect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CheckInspectResponse {
    /// Stable identifier of the check that ran.
    pub check_id: String,
    /// Aggregate outcome status for this inspection.
    pub status: CheckStatus,
    /// Structured findings produced by the inspection.
    #[serde(default)]
    pub findings: Vec<CheckFinding>,
    /// Optional gate verdict reported for host-owned auditability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_verdict: Option<CheckGateVerdict>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_dtos_roundtrip_and_omit_optional_nones() {
        let req = CheckInspectRequest {
            root_dir: "/workspace".to_string(),
            version: "1.2.3".to_string(),
            tag_name: "v1.2.3".to_string(),
            channel: "stable".to_string(),
            phase: CheckPhase::Doctor,
            dry_run: true,
            files: vec!["Cargo.toml".to_string()],
        };
        let encoded = serde_json::to_string(&req).unwrap();
        assert_eq!(serde_json::from_str::<CheckInspectRequest>(&encoded).unwrap(), req);

        let resp = CheckInspectResponse {
            check_id: "license".to_string(),
            status: CheckStatus::Drift,
            findings: vec![CheckFinding {
                status: CheckStatus::Drift,
                code: "license/missing-spdx".to_string(),
                message: "SPDX header missing".to_string(),
                subject_path: Some("src/lib.rs".to_string()),
                remediation: None,
            }],
            gate_verdict: None,
        };
        let resp_json = serde_json::to_string(&resp).unwrap();
        assert!(!resp_json.contains("\"remediation\""));
        assert!(!resp_json.contains("\"gate_verdict\""));
        assert_eq!(serde_json::from_str::<CheckInspectResponse>(&resp_json).unwrap(), resp);
    }
}
