//! `cutver doctor --fix [--dry-run] [--json]`: transactional drift remediation (ADR-0018).

use crate::bump::{self, DoctorFixOutcome};
use crate::cli::machine::FailureCode;
use crate::cli::path::relativize_path;
use crate::config::Config;
use crate::contract::{DoctorFixJson, DoctorReport, VersionDriftJson, render_report_json};

use super::dispatch::print_error;

pub fn run_doctor_fix(config: &Config, dry_run: bool, machine: bool) -> i32 {
    let outcome = match bump::doctor_fix(config, dry_run) {
        Ok(outcome) => outcome,
        Err(err) => {
            print_error(FailureCode::Doctor, err);
            return 1;
        }
    };
    let exit_code = fix_exit_code(&outcome);
    if machine {
        return emit_fix_json(config, &outcome, exit_code);
    }
    emit_fix_human(config, &outcome);
    exit_code
}

fn fix_exit_code(outcome: &DoctorFixOutcome) -> i32 {
    if !outcome.remaining_drift.is_empty() {
        return 2;
    }
    if outcome.dry_run && !outcome.fixed.is_empty() {
        return 2;
    }
    0
}

fn emit_fix_json(config: &Config, outcome: &DoctorFixOutcome, exit_code: i32) -> i32 {
    let remaining: Vec<VersionDriftJson> = outcome
        .remaining_drift
        .iter()
        .map(|d| VersionDriftJson::from_drift(d, Some(&config.root_dir)))
        .collect();
    let fixed: Vec<VersionDriftJson> = outcome
        .fixed
        .iter()
        .map(|f| VersionDriftJson {
            path: relativize_path(&f.path, Some(&config.root_dir)),
            expected: f.to.clone(),
            actual: f.from.clone(),
        })
        .collect();
    let mut report = DoctorReport::new(remaining, None, None);
    report.fixes = Some(DoctorFixJson {
        dry_run: outcome.dry_run,
        fixed,
        unfixed_count: outcome.remaining_drift.len(),
    });
    match render_report_json(&report) {
        Ok(text) => {
            println!("{text}");
            exit_code
        }
        Err(err) => {
            print_error(
                FailureCode::Doctor,
                format!("failed to render doctor --fix JSON: {err}"),
            );
            1
        }
    }
}

fn emit_fix_human(config: &Config, outcome: &DoctorFixOutcome) {
    if outcome.fixed.is_empty() && outcome.remaining_drift.is_empty() {
        println!("no fixable version drift detected");
        return;
    }
    let verb = if outcome.dry_run { "would fix" } else { "fixed" };
    for entry in &outcome.fixed {
        let rel = relativize_path(&entry.path, Some(&config.root_dir));
        println!("{verb} {rel}: {} -> {}", entry.from, entry.to);
    }
    for drift in &outcome.remaining_drift {
        let rel = relativize_path(&drift.path, Some(&config.root_dir));
        println!(
            "remaining drift {rel}: expected {}, found {}",
            drift.expected, drift.actual
        );
    }
}
