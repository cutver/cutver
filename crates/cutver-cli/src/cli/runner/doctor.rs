//! The `doctor` run: one read of the workspace, two renderers.
//!
//! The drift blocks live here rather than in `src/cli/doctor.rs` because that file is under the
//! 400-line source ceiling of `CONTRACT.md:174` as a ratchet entry — it may shrink but not grow — and
//! this module is the command that decides when the blocks are printed. `src/cli/doctor.rs` keeps the
//! report types and the dashboard grid.

use std::fmt::Write as _;
use std::path::Path;

use crate::bump::NotesDrift;
use crate::bump::{self, ChangelogDrift, Drift};
use crate::cli::doctor::{
    ChangelogDriftJson, DoctorReport, NotesDriftJson, VersionDriftJson, apply_workspace, plugin_section,
    render_report_json, render_workspace_drift,
};
use crate::cli::path::relativize_path;
use crate::cli::style::Theme;
use crate::config;

use super::dispatch::{print_error, print_error_prefixed};
use crate::cli::machine::FailureCode;

/// Validates the workspace and reports drift.
///
/// Two readers, one run. The human path renders the dashboard, the drift blocks and the suggested
/// fixes on the same channels it always used. The machine path (`--json`) writes one object to
/// stdout and renders nothing, so a CI job reads drift as data instead of scraping prose. The exit
/// code is the outcome either way: `0` clean, `2` drift, `1` a check could not run.
pub fn run_doctor(config: &config::Config, check_changelog: bool, check_notes: bool, machine: bool) -> i32 {
    let err_theme = Theme::stderr();
    let out_theme = Theme::stdout();

    let diagnosis = match bump::doctor_full(config) {
        Ok(diagnosis) => diagnosis,
        Err(e) => {
            print_error(FailureCode::Doctor, e);
            return 1;
        }
    };
    let (version_drift, source_version, workspace_diag, plugin_checks) = (
        diagnosis.version_drift,
        diagnosis.source_version,
        diagnosis.workspace,
        diagnosis.plugin_checks,
    );

    let changelog_drift = if check_changelog {
        match bump::doctor_changelog(config) {
            Ok(drift) => Some(drift),
            Err(e) => {
                print_error_prefixed(FailureCode::ChangelogCheck, "Error checking changelog:", e);
                return 1;
            }
        }
    } else {
        None
    };

    let notes_drift = if check_notes {
        match bump::doctor_notes(config) {
            Ok(drift) => Some(drift),
            Err(e) => {
                print_error_prefixed(FailureCode::Doctor, "Error checking release notes:", e);
                return 1;
            }
        }
    } else {
        None
    };

    let plugin_check_drift = plugin_checks.iter().any(bump::PluginCheckOutcome::is_blocking_drift);
    let has_drift = !version_drift.is_empty()
        || workspace_diag.has_blocking_drift()
        || plugin_check_drift
        || changelog_drift.as_ref().is_some_and(|drift| !drift.is_empty())
        || notes_drift.as_ref().is_some_and(|drift| !drift.is_empty());

    if machine {
        let mut report = DoctorReport::new(
            version_drift
                .iter()
                .map(|drift| VersionDriftJson::from_drift(drift, Some(&config.root_dir)))
                .collect(),
            changelog_drift.as_ref().map(ChangelogDriftJson::from_drift),
            notes_drift.as_ref().map(NotesDriftJson::from_drift),
        );
        report.warnings = config
            .deprecations
            .iter()
            .map(|deprecation| deprecation.message())
            .collect();
        // #268 S5, D1: what resolution recorded for every plugin, and why the manager could not be
        // built when that is what happened. Both are data here, on the same run as the drift.
        (report.plugins, report.plugin_load_error) = plugin_section(config);
        // #326 gap 8: every declared need, with the status this host gives it. Always an array, so
        // the pinned key set has no conditional member.
        report.needs = config.needs.resolve(&config.root_dir);
        apply_workspace(&mut report, &workspace_diag);
        if !plugin_checks.is_empty() {
            if plugin_check_drift {
                report.ok = false;
            }
            report.plugin_checks = Some(
                plugin_checks
                    .iter()
                    .map(|outcome| crate::contract::PluginCheckJson {
                        plugin: outcome.plugin.clone(),
                        check_id: outcome.response.check_id.clone(),
                        status: outcome.response.status,
                        advisory: outcome.advisory,
                        findings: outcome.response.findings.clone(),
                        gate_verdict: outcome.response.gate_verdict.clone(),
                    })
                    .collect(),
            );
        }
        match render_report_json(&report) {
            Ok(text) => println!("{text}"),
            Err(e) => {
                print_error(
                    FailureCode::Doctor,
                    format!("failed to serialize the diagnosis to JSON: {e}"),
                );
                return 1;
            }
        }
        return if has_drift { 2 } else { 0 };
    }

    if !version_drift.is_empty() {
        eprint!(
            "{}",
            render_version_drift(&version_drift, Some(&config.root_dir), &err_theme)
        );
    }

    for warning in workspace_diag.warnings() {
        eprintln!("warning: {warning}");
    }

    if workspace_diag.has_blocking_drift() {
        eprint!("{}", render_workspace_drift(&workspace_diag, &err_theme));
    }

    if let Some(drift) = &changelog_drift
        && !drift.is_empty()
    {
        eprint!("{}", render_changelog_drift(drift, &err_theme));
    }

    if let Some(drift) = &notes_drift
        && !drift.is_empty()
    {
        eprint!("{}", render_notes_drift(drift, &err_theme));
    }

    let plugin_block = render_plugin_checks(&plugin_checks, &err_theme);
    if !plugin_block.is_empty() {
        eprint!("{plugin_block}");
    }

    if has_drift {
        return 2;
    }

    print!(
        "{}",
        crate::cli::doctor::render_dashboard(
            config,
            check_changelog,
            check_notes,
            Some(&source_version.to_string()),
            &out_theme
        )
    );
    0
}

/// Renders version drift diagnostic block answering: what, where, and how to fix.
pub fn render_version_drift(drifts: &[Drift], root_dir: Option<&Path>, theme: &Theme) -> String {
    let mut out = String::new();
    let count = drifts.len();
    let count_styled = theme.accent(count.to_string());
    let _ = writeln!(
        out,
        "{} Version drift detected ({count_styled} manifest(s) out of sync):",
        theme.error_icon()
    );

    for Drift { path, expected, actual } in drifts {
        let norm_path = relativize_path(path, root_dir);
        let exp = theme.accent(expected);
        let act = theme.error(actual);
        let _ = writeln!(out, "  {} {norm_path}: expected {exp}, found {act}", theme.bullet());
    }

    let _ = writeln!(out, "\nSuggested fix:");
    let _ = writeln!(
        out,
        "  {} Align version numbers manually across all files.",
        theme.bullet()
    );
    let bump_cmd = theme.accent("cutver release bump patch");
    let _ = writeln!(
        out,
        "  {} Or run '{bump_cmd}' to synchronize all manifests in one step.",
        theme.bullet()
    );
    out
}

/// Renders changelog drift diagnostic block.
pub fn render_changelog_drift(cl_drift: &ChangelogDrift, theme: &Theme) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} Changelog drift detected:", theme.error_icon());

    append_missing_changelog(&mut out, &cl_drift.missing_in_changelog, theme);
    append_orphan_sections(&mut out, &cl_drift.orphan_sections, theme);

    let _ = writeln!(out, "\nSuggested next steps:");
    let cmd = theme.accent("cutver changelog show <version>");
    let _ = writeln!(
        out,
        "  {} Add missing release sections to CHANGELOG.md or query with '{cmd}'.",
        theme.bullet()
    );
    let _ = writeln!(
        out,
        "  {} Check if orphan versions were tagged with a different prefix or not yet pushed.",
        theme.bullet()
    );
    out
}

fn append_missing_changelog(out: &mut String, tags: &[String], theme: &Theme) {
    if tags.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n  Missing in changelog (Git tag exists):");
    for tag in tags {
        let _ = writeln!(out, "    {} {}", theme.bullet(), theme.accent(tag));
    }
}

fn append_orphan_sections(out: &mut String, sections: &[String], theme: &Theme) {
    if sections.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n  Orphan changelog sections (no Git tag exists):");
    for sec in sections {
        let _ = writeln!(out, "    {} {}", theme.bullet(), theme.error(sec));
    }
}

/// Renders release-notes drift: the tags whose notes file is missing, and the breaking commits a notes
/// file leaves unnamed. Both are blocking before a bump (`odd/tasks/release-notes-gates.md` S2).
pub fn render_notes_drift(drift: &NotesDrift, theme: &Theme) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} Release notes drift detected:", theme.error_icon());

    if !drift.missing_files.is_empty() {
        let _ = writeln!(out, "\n  Tags in scope with no notes file:");
        for tag in &drift.missing_files {
            let _ = writeln!(out, "    {} {}", theme.bullet(), theme.error(tag));
        }
    }

    if !drift.unreferenced_breaking.is_empty() {
        let _ = writeln!(
            out,
            "\n  Breaking commits the notes never name (reference them as #PR or by short hash):"
        );
        for breaking in &drift.unreferenced_breaking {
            let _ = writeln!(
                out,
                "    {} {} in {}",
                theme.bullet(),
                theme.error(&breaking.short_hash),
                theme.accent(&breaking.tag)
            );
        }
    }

    let _ = writeln!(out, "\nSuggested next step:");
    let cmd = theme.accent("cutver changelog latest");
    let _ = writeln!(
        out,
        "  {} Write the notes before cutting the tag; query the range with '{cmd}'.",
        theme.bullet()
    );
    out
}

fn render_plugin_checks(checks: &[bump::PluginCheckOutcome], theme: &Theme) -> String {
    let mut out = String::new();
    for outcome in checks {
        if outcome.response.status == crate::plugin::dto::CheckStatus::Ok && outcome.response.findings.is_empty() {
            continue;
        }
        let icon = if outcome.is_blocking_drift() {
            theme.error_icon()
        } else {
            theme.info_icon()
        };
        let label = if outcome.advisory { " (advisory)" } else { "" };
        let _ = writeln!(
            out,
            "{icon} Plugin check '{}' ({}){label}: {}",
            outcome.response.check_id,
            outcome.plugin,
            outcome.response.status.as_str()
        );
        for finding in &outcome.response.findings {
            let path = finding
                .subject_path
                .as_deref()
                .map(|p| format!(" [{p}]"))
                .unwrap_or_default();
            let _ = writeln!(out, "  {} [{}] {}{path}", theme.bullet(), finding.code, finding.message);
            if let Some(fix) = &finding.remediation {
                let _ = writeln!(out, "    {} {fix}", theme.muted("Fix:"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_render_version_drift() {
        let theme = Theme::new(false);
        let drifts = vec![Drift {
            path: "/path/to/repo/Cargo.toml".into(),
            expected: "1.2.0".into(),
            actual: "1.1.0".into(),
        }];
        let root = Path::new("/path/to/repo");
        let rendered = render_version_drift(&drifts, Some(root), &theme);
        assert!(rendered.contains("Version drift detected (1 manifest(s) out of sync):"));
        assert!(rendered.contains("Cargo.toml: expected 1.2.0, found 1.1.0"));
        assert!(rendered.contains("Suggested fix:"));
        assert!(rendered.contains("cutver release bump patch"));
    }

    #[test]
    fn test_render_changelog_drift() {
        let theme = Theme::new(false);
        let cl_drift = ChangelogDrift {
            missing_in_changelog: vec!["v1.1.0".into()],
            orphan_sections: vec!["1.2.0".into()],
        };
        let rendered = render_changelog_drift(&cl_drift, &theme);
        assert!(rendered.contains("Changelog drift detected:"));
        assert!(rendered.contains("Missing in changelog (Git tag exists):"));
        assert!(rendered.contains("v1.1.0"));
        assert!(rendered.contains("Orphan changelog sections (no Git tag exists):"));
        assert!(rendered.contains("1.2.0"));
        assert!(rendered.contains("Suggested next steps:"));
    }

    #[test]
    fn test_render_notes_drift() {
        let theme = Theme::new(false);
        let drift = NotesDrift {
            missing_files: vec!["v1.2.0".into()],
            unreferenced_breaking: vec![crate::bump::UnreferencedBreaking {
                tag: "v1.3.0".into(),
                short_hash: "abc1234".into(),
            }],
        };
        let rendered = render_notes_drift(&drift, &theme);
        assert!(rendered.contains("Release notes drift detected:"));
        assert!(
            rendered.contains("v1.2.0"),
            "the tag without a notes file is named: {rendered}"
        );
        assert!(
            rendered.contains("abc1234"),
            "the unnamed breaking commit is named: {rendered}"
        );
        assert!(rendered.contains("v1.3.0"));
    }
}
