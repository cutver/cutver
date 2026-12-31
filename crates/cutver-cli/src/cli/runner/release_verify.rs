//! `cutver release apply|verify`: digest-bound release execution and readiness verification (ADR-0023).

use serde::Serialize;

use crate::cli::args::{BumpLevel, Channel};
use crate::cli::machine::FailureCode;
use crate::config::{Config, gates};
use crate::contract::Versioned;
use crate::engine::CutverEngine;
use crate::git;
use crate::ports::PlanDigest;

use super::dispatch::print_error;

#[derive(Serialize)]
struct VerifyReport {
    ok: bool,
    branch: String,
    commit: String,
    clean_tree: bool,
    version_drift_count: usize,
    required_gates: Vec<String>,
    missing_gates: Vec<String>,
}

/// Executes a release plan only when its canonical SHA-256 `PlanDigest` and `HEAD` match.
pub fn run_release_apply(
    config: &Config,
    level: BumpLevel,
    raw_digest: &str,
    channel: Option<Channel>,
    dry_run: bool,
    json: bool,
) -> i32 {
    let approved = match PlanDigest::parse(raw_digest) {
        Ok(d) => d,
        Err(msg) => {
            print_error(FailureCode::Bump, msg);
            return 1;
        }
    };
    let ports = crate::ports::EnginePorts::system().with_events(crate::cli::events::sink());
    let engine = CutverEngine::new(ports, crate::engine::PolicyEngine::default());
    let planned = match engine.plan_release(config, level.into(), channel, None, None) {
        Ok(p) => p,
        Err(err) => {
            print_error(FailureCode::Plan, err);
            return 1;
        }
    };
    let head = match git::rev_parse(&config.root_dir, "HEAD") {
        Ok(sha) => sha,
        Err(err) => {
            print_error(FailureCode::Bump, err);
            return 1;
        }
    };
    let authorized = match planned.authorize(&approved, &head) {
        Ok(auth) => auth,
        Err(err) => {
            print_error(FailureCode::Bump, err);
            return 1;
        }
    };
    let doc = match engine.apply_release(config, authorized, level.into(), dry_run, None) {
        Ok(doc) => doc,
        Err(err) => {
            print_error(FailureCode::Bump, err);
            return 1;
        }
    };
    if json {
        return print_json(FailureCode::Bump, doc);
    }
    let verb = if dry_run { "verified (dry-run)" } else { "applied" };
    println!("{verb} release {} ({})", doc.tag, doc.version);
    0
}

/// Verifies release readiness across manifest drift, clean working tree, and required gates.
pub fn run_release_verify(config: &Config, json: bool) -> i32 {
    let ports = crate::ports::EnginePorts::system().with_events(crate::cli::events::sink());
    let engine = CutverEngine::new(ports, crate::engine::PolicyEngine::default());
    let doctor = match engine.doctor(config) {
        Ok(report) => report,
        Err(err) => {
            print_error(FailureCode::Doctor, err);
            return 1;
        }
    };
    let branch = git::current_branch(&config.root_dir).unwrap_or_else(|_| "detached".to_string());
    let commit = match git::rev_parse(&config.root_dir, "HEAD") {
        Ok(sha) => sha,
        Err(err) => {
            print_error(FailureCode::Doctor, err);
            return 1;
        }
    };
    let clean_tree = git::status_files(&config.root_dir)
        .map(|files| files.is_empty())
        .unwrap_or(false);
    let required_gates: Vec<String> = config.gates.require.iter().map(ToString::to_string).collect();
    let missing_gates: Vec<String> = config
        .gates
        .require
        .iter()
        .filter(|gate| gates::read(config, gate).is_none_or(|att| !att.covers(&commit)))
        .map(ToString::to_string)
        .collect();
    let ok = doctor.version_drift.is_empty() && clean_tree && missing_gates.is_empty();
    let report = VerifyReport {
        ok,
        branch,
        commit,
        clean_tree,
        version_drift_count: doctor.version_drift.len(),
        required_gates,
        missing_gates,
    };
    if json {
        let code = print_json(FailureCode::Doctor, report);
        return if code != 0 { code } else { if ok { 0 } else { 1 } };
    }
    println!(
        "verify ok={} branch={} clean_tree={} drift={} missing_gates={}",
        report.ok,
        report.branch,
        report.clean_tree,
        report.version_drift_count,
        report.missing_gates.len()
    );
    if ok { 0 } else { 1 }
}

fn print_json<T: Serialize>(code: FailureCode, doc: T) -> i32 {
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(code, format!("failed to render release JSON: {err}"));
            1
        }
    }
}
