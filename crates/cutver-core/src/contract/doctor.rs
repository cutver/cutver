//! Canonical machine-contract JSON documents for `cutver doctor` (#498, ADR-0023).

use std::path::Path;

use serde::Serialize;

use super::{Versioned, relativize_path};
use crate::bump::{ChangelogDrift, Drift, NotesDrift};
use crate::config::Need;
use crate::plugin::dto::{CheckFinding, CheckGateVerdict, CheckStatus};
use crate::plugin::types::{FilesystemGrant, RuntimeKind};
use crate::workspace::{ConstraintMismatch, DependencyCycle, LockfileMismatch, WorkspaceDiagnostics};

/// The machine form of a diagnosis: what was checked, what it found, and nothing rendered.
#[derive(Debug, Serialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub checks: Vec<DoctorCheck>,
    pub version_drift: Vec<VersionDriftJson>,
    pub changelog_drift: Option<ChangelogDriftJson>,
    pub notes_drift: Option<NotesDriftJson>,
    pub warnings: Vec<String>,
    pub plugins: Vec<PluginJson>,
    pub needs: Vec<Need>,
    pub plugin_load_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_drift: Option<WorkspaceDriftJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixes: Option<DoctorFixJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_checks: Option<Vec<PluginCheckJson>>,
}

/// Additive `check.v1` plugin diagnostic emitted on `doctor --json` only when configured (ADR-0015).
#[derive(Debug, Clone, Serialize)]
pub struct PluginCheckJson {
    pub plugin: String,
    pub check_id: String,
    pub status: CheckStatus,
    pub advisory: bool,
    pub findings: Vec<CheckFinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_verdict: Option<CheckGateVerdict>,
}

/// Transactional `doctor --fix` outcome emitted only when `--fix` is requested (ADR-0018).
#[derive(Debug, Serialize)]
pub struct DoctorFixJson {
    pub dry_run: bool,
    pub fixed: Vec<VersionDriftJson>,
    pub unfixed_count: usize,
}

impl DoctorReport {
    /// Builds the report from what the run observed.
    pub fn new(
        version_drift: Vec<VersionDriftJson>,
        changelog_drift: Option<ChangelogDriftJson>,
        notes_drift: Option<NotesDriftJson>,
    ) -> Self {
        let changelog_drifted = changelog_drift.as_ref().is_some_and(|drift| !drift.is_empty());
        let notes_drifted = notes_drift.as_ref().is_some_and(|drift| !drift.is_empty());
        let ok = version_drift.is_empty() && !changelog_drifted && !notes_drifted;
        let checks = vec![
            DoctorCheck {
                name: "versions",
                status: if version_drift.is_empty() { "ok" } else { "drift" },
            },
            DoctorCheck {
                name: "changelog",
                status: match &changelog_drift {
                    None => "skipped",
                    Some(_) if changelog_drifted => "drift",
                    Some(_) => "ok",
                },
            },
            DoctorCheck {
                name: "notes",
                status: match &notes_drift {
                    None => "skipped",
                    Some(_) if notes_drifted => "drift",
                    Some(_) => "ok",
                },
            },
        ];
        Self {
            ok,
            checks,
            version_drift,
            changelog_drift,
            notes_drift,
            warnings: Vec::new(),
            plugins: Vec::new(),
            needs: Vec::new(),
            plugin_load_error: None,
            workspace_drift: None,
            fixes: None,
            plugin_checks: None,
        }
    }
}

/// One declared check and what it concluded: `ok`, `drift`, or `skipped`.
#[derive(Debug, Serialize)]
pub struct DoctorCheck {
    pub name: &'static str,
    pub status: &'static str,
}

/// A manifest whose version disagrees with the source of truth.
#[derive(Debug, Serialize)]
pub struct VersionDriftJson {
    pub path: String,
    pub expected: String,
    pub actual: String,
}

impl VersionDriftJson {
    /// Projects a [`Drift`] with the path relativized with forward slashes.
    pub fn from_drift(drift: &Drift, root_dir: Option<&Path>) -> Self {
        Self {
            path: relativize_path(&drift.path, root_dir),
            expected: drift.expected.clone(),
            actual: drift.actual.clone(),
        }
    }
}

/// The changelog half of the diagnosis.
#[derive(Debug, Serialize)]
pub struct ChangelogDriftJson {
    pub missing_in_changelog: Vec<String>,
    pub orphan_sections: Vec<String>,
}

impl ChangelogDriftJson {
    /// Projects a [`ChangelogDrift`].
    pub fn from_drift(drift: &ChangelogDrift) -> Self {
        Self {
            missing_in_changelog: drift.missing_in_changelog.clone(),
            orphan_sections: drift.orphan_sections.clone(),
        }
    }

    /// True when neither half found anything.
    pub fn is_empty(&self) -> bool {
        self.missing_in_changelog.is_empty() && self.orphan_sections.is_empty()
    }
}

/// Notes drift in the shape `doctor --json` publishes.
#[derive(Debug, Serialize)]
pub struct NotesDriftJson {
    pub missing_files: Vec<String>,
    pub unreferenced_breaking: Vec<BreakingJson>,
}

/// One breaking commit a notes file fails to name.
#[derive(Debug, Serialize)]
pub struct BreakingJson {
    pub tag: String,
    pub short_hash: String,
}

impl NotesDriftJson {
    /// Projects a [`NotesDrift`].
    pub fn from_drift(drift: &NotesDrift) -> Self {
        Self {
            missing_files: drift.missing_files.clone(),
            unreferenced_breaking: drift
                .unreferenced_breaking
                .iter()
                .map(|breaking| BreakingJson {
                    tag: breaking.tag.clone(),
                    short_hash: breaking.short_hash.clone(),
                })
                .collect(),
        }
    }

    /// True when neither rule found anything.
    pub fn is_empty(&self) -> bool {
        self.missing_files.is_empty() && self.unreferenced_breaking.is_empty()
    }
}

/// One declared plugin with its capabilities and resolved grants.
#[derive(Debug, Serialize)]
pub struct PluginJson {
    pub name: String,
    pub runtime: RuntimeKind,
    pub capabilities: Vec<String>,
    pub grants: Vec<GrantJson>,
    pub env_grants: Vec<EnvGrantJson>,
}

/// One `permissions.env` grant of a declared plugin.
#[derive(Debug, Serialize)]
pub struct EnvGrantJson {
    pub key: String,
    pub set: bool,
}

/// What the plugin's runtime does with one `permissions.filesystem` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantEffect {
    Applied,
    Ignored,
}

impl GrantEffect {
    /// The effect a runtime has on every sandbox grant.
    pub const fn of(runtime: RuntimeKind) -> Self {
        match runtime {
            RuntimeKind::Wasm => Self::Applied,
            RuntimeKind::Process => Self::Ignored,
        }
    }
}

/// One resolved `permissions.filesystem` grant of a declared plugin.
#[derive(Debug, Serialize)]
pub struct GrantJson {
    pub declared: String,
    pub resolved: String,
    pub canonical: Option<String>,
    pub location: &'static str,
    pub effect: GrantEffect,
}

impl GrantJson {
    /// Projects one resolved grant and derives where its host directory sits.
    pub fn from_grant(grant: &FilesystemGrant, root_dir: &Path, runtime: RuntimeKind) -> Self {
        let location = match &grant.canonical {
            Some(canonical) if Path::new(canonical).starts_with(root_dir) => "inside",
            Some(_) => "outside",
            None => "unresolved",
        };
        Self {
            declared: grant.declared.clone(),
            resolved: grant.resolved.clone(),
            canonical: grant.canonical.clone(),
            location,
            effect: GrantEffect::of(runtime),
        }
    }
}

/// Structured workspace graph drift emitted on `doctor --json` only when blocking drift exists.
#[derive(Debug, Serialize)]
pub struct WorkspaceDriftJson {
    pub constraint_mismatches: Vec<ConstraintMismatchJson>,
    pub blocking_cycles: Vec<CycleJson>,
    pub lockfile_mismatches: Vec<LockfileMismatchJson>,
}

/// One internal workspace dependency requirement mismatch.
#[derive(Debug, Serialize)]
pub struct ConstraintMismatchJson {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub requirement: String,
    pub target_version: String,
    pub invalid_requirement: bool,
}

/// One blocking cycle in the workspace dependency graph.
#[derive(Debug, Serialize)]
pub struct CycleJson {
    pub nodes: Vec<String>,
}

/// One lockfile entry disagreeing with a workspace manifest.
#[derive(Debug, Serialize)]
pub struct LockfileMismatchJson {
    pub lockfile: String,
    pub package: String,
    pub manifest_path: String,
    pub expected: String,
    pub actual: Option<String>,
}

impl WorkspaceDriftJson {
    /// Converts blocking workspace diagnostics into JSON form, returning `None` when clean.
    pub fn from_diagnostics(diag: &WorkspaceDiagnostics) -> Option<Self> {
        if !diag.has_blocking_drift() {
            return None;
        }
        Some(Self {
            constraint_mismatches: diag
                .constraint_mismatches
                .iter()
                .map(ConstraintMismatchJson::from_domain)
                .collect(),
            blocking_cycles: diag.blocking_cycles.iter().map(CycleJson::from_domain).collect(),
            lockfile_mismatches: diag
                .lockfile_mismatches
                .iter()
                .map(LockfileMismatchJson::from_domain)
                .collect(),
        })
    }
}

impl ConstraintMismatchJson {
    fn from_domain(m: &ConstraintMismatch) -> Self {
        Self {
            from: m.from.clone(),
            to: m.to.clone(),
            kind: m.kind.as_str().to_string(),
            requirement: m.requirement.clone(),
            target_version: m.target_version.clone(),
            invalid_requirement: m.invalid_requirement,
        }
    }
}

impl CycleJson {
    fn from_domain(c: &DependencyCycle) -> Self {
        Self { nodes: c.nodes.clone() }
    }
}

impl LockfileMismatchJson {
    fn from_domain(m: &LockfileMismatch) -> Self {
        Self {
            lockfile: m.lockfile.clone(),
            package: m.package.clone(),
            manifest_path: m.manifest_path.clone(),
            expected: m.expected.clone(),
            actual: m.actual.clone(),
        }
    }
}

/// Renders the report as the pretty versioned JSON object `doctor --json` prints.
pub fn render_report_json(report: &DoctorReport) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&Versioned::new(report))
}
