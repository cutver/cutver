use std::fmt::Write as _;

use crate::cli::path::relativize_path;
use crate::config::Config;
pub use crate::contract::{
    BreakingJson, ChangelogDriftJson, DoctorCheck, DoctorReport, EnvGrantJson, GrantEffect, GrantJson, NotesDriftJson,
    PluginJson, VersionDriftJson, WorkspaceDriftJson, render_report_json,
};

mod needs;
mod notes;
mod plugins;
mod workspace;

pub use needs::render_need_rows;
pub use plugins::plugin_section;
pub use workspace::{apply_workspace, render_workspace_drift};

use plugins::{build_manager, render_plugin_rows};

/// Renders the complete status dashboard grid for valid doctor runs.
pub fn render_dashboard(
    config: &Config,
    check_changelog: bool,
    check_notes: bool,
    source_version: Option<&str>,
    theme: &crate::cli::style::Theme,
) -> String {
    let mut out = String::new();
    let filename = "cutver.toml";
    let _ = writeln!(out, "{} {} is valid\n", theme.success_icon(), theme.bold(filename));

    let config_val = format!("valid ({filename})");
    // D1: one construction, and its failure is a row below instead of a `.ok()` that hides it.
    let manager = build_manager(config);
    // S6 (#381): the version is the one the run's drift pass already read. Rendering the row must not
    // read the primary manifest again — with `runtime = "process"` a second read is a second child
    // process for a document whose version this run is holding.
    let manifest_val = format_manifest_summary(config, theme, source_version);
    let preflight_val = format_preflight_summary(config);

    render_grid_row(&mut out, "Configuration", &config_val, theme);
    render_grid_row(&mut out, "Manifests", &manifest_val, theme);
    render_grid_row(&mut out, "Preflight", &preflight_val, theme);
    render_plugin_rows(&mut out, config, manager.as_ref().err().map(String::as_str), theme);
    render_need_rows(&mut out, config, theme);

    if check_changelog {
        render_grid_row(&mut out, "Changelog", "consistent with Git tags", theme);
    }

    if check_notes {
        render_grid_row(&mut out, "Release notes", "every tag in scope has notes", theme);
    }

    out
}

/// Renders a single tabular row aligned to a fixed 16-character label width.
pub fn render_grid_row(out: &mut String, label: &str, value: &str, theme: &crate::cli::style::Theme) {
    let padded = pad_right(label, 16);
    let _ = writeln!(out, "  {}{value}", theme.muted(padded));
}

/// Formats the summary text for manifests row.
fn format_manifest_summary(config: &Config, theme: &crate::cli::style::Theme, source_version: Option<&str>) -> String {
    let total = config.manifest.len();
    let primary = config.primary_manifest();

    let (path_str, ver_str) = match primary {
        Some(m) => {
            // `None` reaches this row only from a direct call with no drift pass behind it (a test),
            // or a hand-built `Config`: the command fails before rendering when it could not read the
            // primary, so a run never prints `unknown` for a document it did not read.
            let ver = source_version.unwrap_or("unknown").to_string();
            let rel_path = relativize_path(m.path.as_str(), Some(&config.root_dir));
            (rel_path, ver)
        }
        None => return "0 tracked".to_string(),
    };

    let styled_ver = theme.accent(&ver_str);
    if total <= 1 {
        let count_str = theme.accent(total.to_string());
        return format!("{count_str} tracked ({path_str} @ {styled_ver})");
    }

    let remaining = total - 1;
    let count_str = theme.accent(total.to_string());
    let more_str = theme.muted(format!("+{remaining} more"));
    format!("{count_str} tracked ({path_str} @ {styled_ver}, {more_str})")
}

/// Formats the summary text for preflight row.
fn format_preflight_summary(config: &Config) -> String {
    match config.preflight.as_slice() {
        [] => "0 steps defined".to_string(),
        [(name, step)] => format!("1 step defined ({name}: {})", step.command),
        _ => format!("{} steps defined", config.preflight.len()),
    }
}

fn pad_right(text: &str, width: usize) -> String {
    let count = width.saturating_sub(text.len());
    format!("{text}{}", " ".repeat(count))
}

#[cfg(test)]
mod report_tests {
    use super::*;

    fn drift() -> VersionDriftJson {
        VersionDriftJson {
            path: "b.json".into(),
            expected: "1.1.0".into(),
            actual: "1.0.0".into(),
        }
    }

    #[test]
    fn a_drifted_run_reports_the_path_and_marks_the_check_that_did_not_run_as_skipped() {
        let report = DoctorReport::new(vec![drift()], None, None);

        assert!(!report.ok);
        assert_eq!(report.checks.len(), 3);
        assert_eq!((report.checks[0].name, report.checks[0].status), ("versions", "drift"));
        assert_eq!(
            (report.checks[1].name, report.checks[1].status),
            ("changelog", "skipped"),
            "a check that did not run is not an empty result"
        );
        assert_eq!(
            (report.checks[2].name, report.checks[2].status),
            ("notes", "skipped"),
            "the notes gate is opt-in too"
        );

        let json = render_report_json(&report).expect("the report serializes");
        assert!(
            json.trim_start().starts_with("{\n  \"schemaVersion\": 1,"),
            "the schema version is the first key: {json}"
        );
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("the report is valid JSON");
        assert_eq!(parsed["ok"], false, "{json}");
        assert_eq!(parsed["version_drift"][0]["path"], "b.json", "{json}");
        assert!(parsed["changelog_drift"].is_null(), "{json}");
    }

    #[test]
    fn a_clean_run_is_ok_and_every_check_that_ran_says_ok() {
        let report = DoctorReport::new(
            Vec::new(),
            Some(ChangelogDriftJson {
                missing_in_changelog: Vec::new(),
                orphan_sections: Vec::new(),
            }),
            None,
        );

        assert!(report.ok);
        assert_eq!(report.checks[1].status, "ok");

        let json = render_report_json(&report).expect("the report serializes");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("the report is valid JSON");
        assert_eq!(parsed["ok"], true, "{json}");
        assert_eq!(
            parsed["version_drift"].as_array().map(Vec::len),
            Some(0),
            "an empty result is an empty array, never absent: {json}"
        );
    }

    #[test]
    fn a_changelog_drift_marks_both_halves() {
        let report = DoctorReport::new(
            Vec::new(),
            Some(ChangelogDriftJson {
                missing_in_changelog: vec!["v1.2.0".into()],
                orphan_sections: vec!["1.1.0".into()],
            }),
            None,
        );

        assert!(!report.ok);
        assert_eq!(report.checks[0].status, "ok");
        assert_eq!(report.checks[1].status, "drift");

        let json = render_report_json(&report).expect("the report serializes");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("the report is valid JSON");
        assert_eq!(parsed["changelog_drift"]["missing_in_changelog"][0], "v1.2.0", "{json}");
        assert_eq!(parsed["changelog_drift"]["orphan_sections"][0], "1.1.0", "{json}");
    }

    #[test]
    fn notes_drift_makes_the_run_not_ok_and_names_the_check() {
        let report = DoctorReport::new(
            Vec::new(),
            None,
            Some(NotesDriftJson {
                missing_files: vec!["v1.2.0".into()],
                unreferenced_breaking: vec![BreakingJson {
                    tag: "v1.3.0".into(),
                    short_hash: "abc1234".into(),
                }],
            }),
        );

        assert!(!report.ok);
        assert_eq!((report.checks[2].name, report.checks[2].status), ("notes", "drift"));

        let json = render_report_json(&report).expect("the report serializes");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("the report is valid JSON");
        assert_eq!(parsed["notes_drift"]["missing_files"][0], "v1.2.0", "{json}");
        assert_eq!(
            parsed["notes_drift"]["unreferenced_breaking"][0]["short_hash"], "abc1234",
            "{json}"
        );
    }
}
