//! `cutver gate inspect|trust`: inspect recorded attestations and `[gates.trust]` policy (ADR-0023).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cli::machine::FailureCode;
use crate::config::gates::{self, GateName};
use crate::contract::Versioned;
use crate::warnings::WarningSink;

use super::super::dispatch::print_error;
use super::super::loading::load_config;

#[derive(Serialize)]
struct InspectDoc {
    gate: String,
    commit: String,
    conclusion: String,
    verified_at: String,
    timestamp: Option<String>,
    run: Option<String>,
    artifact_count: usize,
    signed: bool,
}

#[derive(Serialize)]
struct TrustDoc {
    configured: bool,
    gates_dir: String,
    require_signed: bool,
    max_age_seconds: Option<u64>,
    issuer: Option<String>,
    workflow_ref: Option<String>,
    trusted_keys_count: usize,
    trust_root_path: Option<String>,
}

pub(super) fn run_inspect(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    raw_gate: String,
    json: bool,
) -> i32 {
    let config = match load_config(warnings, root, config_override) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let gate = match GateName::parse(&raw_gate) {
        Ok(g) => g,
        Err(err) => {
            print_error(FailureCode::Attest, err);
            return 1;
        }
    };
    let Some(att) = gates::read(&config, &gate) else {
        print_error(FailureCode::Attest, format!("no attestation found for gate '{gate}'"));
        return 1;
    };
    let doc = InspectDoc {
        gate: att.gate.to_string(),
        commit: att.commit,
        conclusion: att.conclusion.as_str().to_string(),
        verified_at: att.verified_at,
        timestamp: att.timestamp,
        run: att.run,
        artifact_count: att.artifacts.as_ref().map_or(0, Vec::len),
        signed: att.signature.is_some(),
    };
    if json {
        return print_json(doc);
    }
    println!(
        "{}: {} ({}) verified_at={} signed={} artifacts={}",
        doc.gate, doc.conclusion, doc.commit, doc.verified_at, doc.signed, doc.artifact_count
    );
    0
}

pub(super) fn run_trust(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    json: bool,
) -> i32 {
    let config = match load_config(warnings, root, config_override) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let doc = match &config.gates.trust {
        Some(trust) => TrustDoc {
            configured: true,
            gates_dir: config.gates.dir.clone(),
            require_signed: trust.require_signed,
            max_age_seconds: trust.max_age_seconds,
            issuer: trust.issuer.clone(),
            workflow_ref: trust.workflow_ref.clone(),
            trusted_keys_count: trust.public_keys.len(),
            trust_root_path: trust.trust_root_path.clone(),
        },
        None => TrustDoc {
            configured: false,
            gates_dir: config.gates.dir.clone(),
            require_signed: false,
            max_age_seconds: None,
            issuer: None,
            workflow_ref: None,
            trusted_keys_count: 0,
            trust_root_path: None,
        },
    };
    if json {
        return print_json(doc);
    }
    println!(
        "gates.trust configured={} require_signed={} trusted_keys={} gates_dir={}",
        doc.configured, doc.require_signed, doc.trusted_keys_count, doc.gates_dir
    );
    0
}

fn print_json<T: Serialize>(doc: T) -> i32 {
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Attest, format!("failed to render gate JSON: {err}"));
            1
        }
    }
}
