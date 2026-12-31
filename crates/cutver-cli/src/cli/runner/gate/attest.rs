//! `cutver gate attest`: one gate's verdict recorded for one commit (#326 S8).
//!
//! It lives with the gate family because the tree says so (ADR-0008, S2): `attest` edits nothing, but
//! the verdict it writes is what `gate list` reports and `release publish --require-gate` enforces, so
//! it belongs to the noun it answers about. The command records what somebody else verified; it
//! verifies nothing itself, which is why the docs say an attestation is only as trustworthy as the
//! machine that wrote it (S12).

use std::path::{Path, PathBuf};

use crate::cli::machine::FailureCode;
use crate::config::Config;
use crate::config::gates::{self, GateName};
use crate::warnings::WarningSink;

use super::super::dispatch::print_error;
use super::super::loading::load_config;

/// One `cutver gate attest` invocation, as the argument layer parsed it.
///
/// The fields travel together, so they arrive as one value: the alternative is one parameter per flag,
/// which is what `clippy::too_many_arguments` exists to stop.
pub(super) struct Request {
    pub gate: String,
    pub commit: String,
    pub conclusion: gates::Conclusion,
    pub run: Option<String>,
    pub sign_key: Option<PathBuf>,
    pub artifacts: Vec<PathBuf>,
    pub json: bool,
}

/// Records the verdict and reports it on the channel the invocation asked for.
pub(super) fn run(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    request: Request,
) -> i32 {
    let config: Config = match load_config(warnings, root, config_override) {
        Ok(config) => config,
        Err(code) => return code,
    };
    let gate = match GateName::parse(&request.gate) {
        Ok(gate) => gate,
        Err(error) => {
            print_error(FailureCode::Attest, error);
            return 1;
        }
    };
    let recorded = record_attestation(&config, &gate, &request);
    match recorded {
        Ok(recorded) => report(&recorded, request.json),
        Err(error) => {
            print_error(FailureCode::Attest, error);
            1
        }
    }
}

fn record_attestation(config: &Config, gate: &GateName, request: &Request) -> Result<gates::Recorded, String> {
    if request.sign_key.is_none() && request.artifacts.is_empty() {
        return gates::record(
            config,
            gate,
            &request.commit,
            request.conclusion,
            request.run.as_deref(),
        )
        .map_err(|e| e.to_string());
    }
    record_signed_or_digested(config, gate, request)
}

#[cfg(feature = "attest-verify")]
fn record_signed_or_digested(config: &Config, gate: &GateName, request: &Request) -> Result<gates::Recorded, String> {
    use crate::attest::{AttestationSigner, Ed25519KeySigner, compute_artifact_digests};

    let timestamp = Some(gates::format_rfc3339_utc(std::time::SystemTime::now()));
    let artifacts = if request.artifacts.is_empty() {
        None
    } else {
        Some(compute_artifact_digests(&config.root_dir, &request.artifacts).map_err(|e| e.to_string())?)
    };
    let draft = gates::Attestation {
        gate: gate.clone(),
        commit: request.commit.to_ascii_lowercase(),
        conclusion: request.conclusion,
        verified_at: crate::changelog::format_date(std::time::SystemTime::now()),
        run: request.run.clone(),
        package: None,
        timestamp: timestamp.clone(),
        artifacts: artifacts.clone(),
        signature: None,
    };
    let signature = match &request.sign_key {
        Some(key_path) => {
            let resolved = if key_path.is_absolute() {
                key_path.clone()
            } else {
                config.root_dir.join(key_path)
            };
            let signer = Ed25519KeySigner::from_key_file(&resolved).map_err(|e| e.to_string())?;
            Some(signer.sign_attestation(&draft).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    gates::record_with_options(
        config,
        gate,
        &request.commit,
        request.conclusion,
        gates::RecordOptions {
            run: request.run.as_deref(),
            package: None,
            timestamp,
            artifacts,
            signature,
        },
    )
    .map_err(|e| e.to_string())
}

#[cfg(not(feature = "attest-verify"))]
fn record_signed_or_digested(
    _config: &Config,
    _gate: &GateName,
    _request: &Request,
) -> Result<gates::Recorded, String> {
    Err(crate::attest::AttestationError::FeatureRequired {
        feature: "attest-verify",
        action: "signing attestations or computing artifact SHA-256 digests",
    }
    .to_string())
}

/// Reports the record that was just written, on the channel the invocation asked for (#404 S3).
///
/// The human channel is the one line `attest` always printed; the machine channel is one compact
/// object, and a render that fails is reported through the same envelope rather than panicking.
fn report(recorded: &gates::Recorded, json: bool) -> i32 {
    if !json {
        println!(
            "attested '{}' as {} for commit {} ({})",
            recorded.attestation.gate, recorded.attestation.conclusion, recorded.attestation.commit, recorded.path
        );
        return 0;
    }
    match render_attest_json(recorded) {
        Ok(object) => {
            println!("{object}");
            0
        }
        Err(source) => {
            print_error(
                FailureCode::Attest,
                format!("failed to render the attestation object: {source}"),
            );
            1
        }
    }
}

/// The machine-readable result of `cutver gate attest` (#404 S3).
///
/// Field order is part of the contract, so the shape is a struct rather than a map; `src/cli/json.rs`
/// owns the `schemaVersion` this object opens with and the payload keys are snake_case, like every
/// other surface. `run` is present and `null` when the gate named none, so an adapter parses one
/// shape instead of two.
///
/// `path` is the file the record landed in, spelled relative to the workspace root with forward
/// slashes — the spelling the human line prints and the one `publish --require-gate` reads through
/// `gates::path_of`. A wrapper resolves it against the workspace root it already knows instead of
/// re-deriving the attestation directory from `[gates] dir`.
#[derive(serde::Serialize)]
struct AttestJson<'a> {
    gate: &'a gates::GateName,
    commit: &'a str,
    conclusion: &'a gates::Conclusion,
    verified_at: &'a str,
    run: Option<&'a str>,
    path: &'a str,
}

/// Renders one recorded verdict as the compact object `--json` prints: one line, `schemaVersion`
/// first.
fn render_attest_json(recorded: &gates::Recorded) -> Result<String, serde_json::Error> {
    let fields = AttestJson {
        gate: &recorded.attestation.gate,
        commit: &recorded.attestation.commit,
        conclusion: &recorded.attestation.conclusion,
        verified_at: &recorded.attestation.verified_at,
        run: recorded.attestation.run.as_deref(),
        path: &recorded.path,
    };
    serde_json::to_string(&crate::contract::Versioned::new(&fields))
}
