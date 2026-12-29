//! Machine and human rendering for ADR-0017 Phase 1 workspace graph diagnostics in `doctor`.

use std::fmt::Write as _;

use serde::Serialize;

use crate::cli::doctor::{DoctorCheck, DoctorReport};
use crate::cli::style::Theme;
use crate::workspace::{ConstraintMismatch, DependencyCycle, LockfileMismatch, WorkspaceDiagnostics};

/// Structured workspace graph drift emitted on `doctor --json` only when blocking drift exists.
#[derive(Debug, Serialize)]
pub struct WorkspaceDriftJson {
    pub constraint_mismatches: Vec<ConstraintMismatchJson>,
    pub blocking_cycles: Vec<CycleJson>,
    pub lockfile_mismatches: Vec<LockfileMismatchJson>,
}

#[derive(Debug, Serialize)]
pub struct ConstraintMismatchJson {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub requirement: String,
    pub target_version: String,
    pub invalid_requirement: bool,
}

#[derive(Debug, Serialize)]
pub struct CycleJson {
    pub nodes: Vec<String>,
}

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

/// Applies workspace graph diagnostics to a [`DoctorReport`] without altering clean reports.
pub fn apply_workspace(report: &mut DoctorReport, diag: &WorkspaceDiagnostics) {
    report.warnings.extend(diag.warnings());
    let Some(drift) = WorkspaceDriftJson::from_diagnostics(diag) else {
        return;
    };
    report.ok = false;
    report.checks.push(DoctorCheck {
        name: "workspace",
        status: "drift",
    });
    report.workspace_drift = Some(drift);
}

/// Renders blocking workspace drift diagnostics to stderr with What / Where / Fix details.
pub fn render_workspace_drift(diag: &WorkspaceDiagnostics, theme: &Theme) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} Workspace graph drift detected:", theme.error_icon());
    for line in diag.blocker_lines() {
        let _ = writeln!(out, "  {} {line}", theme.bullet());
    }
    let _ = writeln!(out, "\nSuggested fix:");
    let _ = writeln!(
        out,
        "  {} Align internal dependency requirements, break non-dev cycles, or refresh the lockfile.",
        theme.bullet()
    );
    out
}
