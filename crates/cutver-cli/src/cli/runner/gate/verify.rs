//! `cutver gate verify`: verifies gate attestations against `[gates.trust]` (ADR-0021).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::attest::{VerificationPolicy, VerificationReport, verify_attestation_with_policy};
use crate::cli::machine::FailureCode;
use crate::config::Config;
use crate::config::gates::{self, GateName, GatesTrust};
use crate::contract::Versioned;
use crate::warnings::WarningSink;

use super::super::dispatch::print_error;
use super::super::loading::load_config;

/// Request payload for `cutver gate verify`.
pub(super) struct Request {
    pub gate: Option<String>,
    pub commit: String,
    pub json: bool,
}

#[derive(Serialize)]
struct VerifyJson {
    ok: bool,
    commit: String,
    reports: Vec<VerificationReport>,
}

pub(super) fn run(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    request: Request,
) -> i32 {
    let config = match load_config(warnings, root, config_override) {
        Ok(config) => config,
        Err(code) => return code,
    };
    let Some(trust) = config.gates.trust.clone() else {
        print_error(
            FailureCode::Config,
            "no `[gates.trust]` policy declared in cutver.toml; add `[gates.trust]` with `public_keys` to verify attestations",
        );
        return 1;
    };
    let target_gates = match resolve_gates(&config, request.gate.as_deref()) {
        Ok(list) => list,
        Err(message) => {
            print_error(FailureCode::Attest, message);
            return 1;
        }
    };
    if target_gates.is_empty() {
        print_error(
            FailureCode::Config,
            "no gate named and `[gates] require` is empty; pass `<GATE>` or declare gates in `[gates] require`",
        );
        return 1;
    }
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut reports = Vec::with_capacity(target_gates.len());
    for gate in &target_gates {
        let report = match verify_one(&config, gate, &request.commit, &trust, now_unix) {
            Ok(report) => report,
            Err(err) => {
                print_error(FailureCode::Attest, err);
                return 1;
            }
        };
        reports.push(report);
    }
    emit_outcome(&request.commit, &reports, request.json)
}

fn resolve_gates(config: &Config, requested: Option<&str>) -> Result<Vec<GateName>, String> {
    let Some(raw) = requested else {
        return Ok(config.gates.require.clone());
    };
    let gate = GateName::parse(raw).map_err(|e| e.to_string())?;
    Ok(vec![gate])
}

fn verify_one(
    config: &Config,
    gate: &GateName,
    commit: &str,
    trust: &GatesTrust,
    now_unix: u64,
) -> Result<VerificationReport, String> {
    let Some(attestation) = gates::read(config, gate) else {
        let dir = gates::relative(config, &gates::dir(config));
        return Err(format!(
            "gate '{gate}' has no readable attestation in '{dir}' for commit {commit}"
        ));
    };
    let policy = VerificationPolicy {
        expected_commit: commit.to_string(),
        expected_package: None,
        root_dir: config.root_dir.clone(),
        now_unix,
        trust: trust.clone(),
    };
    verify_attestation_with_policy(&attestation, &policy).map_err(|e| e.to_string())
}

fn emit_outcome(commit: &str, reports: &[VerificationReport], json: bool) -> i32 {
    let ok = reports.iter().all(VerificationReport::passed);
    if json {
        return emit_json(ok, commit, reports);
    }
    for report in reports {
        println!(
            "gate '{}' integrity={:?} compliance={:?} freshness={:?}",
            report.gate, report.integrity.status, report.compliance.status, report.freshness.status
        );
        if !report.passed() {
            println!("  detail: {}", report.failure_summary());
        }
    }
    i32::from(!ok)
}

fn emit_json(ok: bool, commit: &str, reports: &[VerificationReport]) -> i32 {
    let payload = VerifyJson {
        ok,
        commit: commit.to_string(),
        reports: reports.to_vec(),
    };
    match serde_json::to_string(&Versioned::new(&payload)) {
        Ok(line) => {
            println!("{line}");
            i32::from(!ok)
        }
        Err(err) => {
            print_error(
                FailureCode::Attest,
                format!("failed to render verification JSON: {err}"),
            );
            1
        }
    }
}
