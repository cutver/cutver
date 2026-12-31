//! Hexagonal ports and unmerged three-verdict report for gate attestations (ADR-0021).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::gates::{Attestation, AttestationSignature, GatesTrust};

/// Outcome of one independent verification dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictStatus {
    Pass,
    Fail,
    Skipped,
}

/// One verification verdict with a human-readable diagnostic reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckVerdict {
    pub status: VerdictStatus,
    pub detail: String,
}

impl CheckVerdict {
    pub fn pass(detail: impl Into<String>) -> Self {
        Self {
            status: VerdictStatus::Pass,
            detail: detail.into(),
        }
    }

    pub fn fail(detail: impl Into<String>) -> Self {
        Self {
            status: VerdictStatus::Fail,
            detail: detail.into(),
        }
    }

    pub fn skipped(detail: impl Into<String>) -> Self {
        Self {
            status: VerdictStatus::Skipped,
            detail: detail.into(),
        }
    }
}

/// Three separate fail-closed verdicts emitted by `cutver gate verify` and `guard::verify_gates`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub gate: String,
    pub integrity: CheckVerdict,
    pub compliance: CheckVerdict,
    pub freshness: CheckVerdict,
}

impl VerificationReport {
    /// True only when both Integrity and Compliance pass and Freshness did not fail.
    pub fn passed(&self) -> bool {
        self.integrity.status == VerdictStatus::Pass
            && self.compliance.status == VerdictStatus::Pass
            && self.freshness.status != VerdictStatus::Fail
    }

    /// Compact summary of failing dimensions for error messages.
    pub fn failure_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.integrity.status == VerdictStatus::Fail {
            parts.push(format!("integrity: {}", self.integrity.detail));
        }
        if self.compliance.status == VerdictStatus::Fail {
            parts.push(format!("compliance: {}", self.compliance.detail));
        }
        if self.freshness.status == VerdictStatus::Fail {
            parts.push(format!("freshness: {}", self.freshness.detail));
        }
        parts.join("; ")
    }
}

/// Policy inputs passed to [`AttestationVerifier::verify`].
#[derive(Debug, Clone)]
pub struct VerificationPolicy {
    pub expected_commit: String,
    pub expected_package: Option<String>,
    pub root_dir: PathBuf,
    pub now_unix: u64,
    pub trust: GatesTrust,
}

/// Errors surfaced by attestation signing, verification, and trust-root ports.
#[derive(Debug, Error)]
pub enum AttestationError {
    #[error(
        "{action} requires a binary compiled with `--features {feature}` (ADR-0021). Rebuild with `cargo build --features {feature}`."
    )]
    FeatureRequired {
        feature: &'static str,
        action: &'static str,
    },
    #[error("invalid attestation key: {0}")]
    InvalidKey(String),
    #[error("invalid attestation envelope: {0}")]
    InvalidEnvelope(String),
    #[error("attestation signature verification failed: {0}")]
    InvalidSignature(String),
    #[error("attestation I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Signs an [`Attestation`] into a serialized signature envelope.
pub trait AttestationSigner: Send + Sync {
    /// Returns the encoded public key string suitable for `[gates.trust] public_keys`.
    fn public_key_encoded(&self) -> String;

    /// Signs `attestation` as an in-toto Statement v1 inside a DSSE envelope.
    fn sign_attestation(&self, attestation: &Attestation) -> Result<AttestationSignature, AttestationError>;
}

/// Supplies trusted public keys for offline attestation verification.
pub trait TrustRootProvider: Send + Sync {
    fn trusted_public_keys(&self) -> Result<Vec<String>, AttestationError>;
}

/// Verifies an [`Attestation`] against a [`VerificationPolicy`] and returns unmerged verdicts.
pub trait AttestationVerifier: Send + Sync {
    fn verify(
        &self,
        attestation: &Attestation,
        policy: &VerificationPolicy,
        trust_root: &dyn TrustRootProvider,
    ) -> Result<VerificationReport, AttestationError>;
}

/// Default [`TrustRootProvider`] backed directly by `[gates.trust] public_keys`.
#[derive(Debug, Clone)]
pub struct ConfigTrustRootProvider {
    public_keys: Vec<String>,
}

impl ConfigTrustRootProvider {
    pub fn new(public_keys: Vec<String>) -> Self {
        Self { public_keys }
    }
}

impl TrustRootProvider for ConfigTrustRootProvider {
    fn trusted_public_keys(&self) -> Result<Vec<String>, AttestationError> {
        Ok(self.public_keys.clone())
    }
}

/// Verifies an attestation using the compiled offline backend, failing closed when the
/// `attest-verify` feature is absent (ADR-0021 rule 6).
pub fn verify_attestation_with_policy(
    attestation: &Attestation,
    policy: &VerificationPolicy,
) -> Result<VerificationReport, AttestationError> {
    #[cfg(feature = "attest-verify")]
    {
        let verifier = super::ed25519::OfflineAttestationVerifier;
        let trust_root = ConfigTrustRootProvider::new(policy.trust.public_keys.clone());
        verifier.verify(attestation, policy, &trust_root)
    }
    #[cfg(not(feature = "attest-verify"))]
    {
        let _ = (attestation, policy);
        Err(AttestationError::FeatureRequired {
            feature: "attest-verify",
            action: "verifying `[gates.trust]` policy",
        })
    }
}
