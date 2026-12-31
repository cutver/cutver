//! Human rendering for ADR-0017 workspace graph diagnostics in `doctor`.

use std::fmt::Write as _;

use crate::cli::style::Theme;
pub use crate::contract::{DoctorCheck, DoctorReport, WorkspaceDriftJson};
use crate::workspace::WorkspaceDiagnostics;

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
