//! in-toto Statement v1 and DSSE v1.0.2 envelope types and PAE encoding (ADR-0021).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::gates::{ArtifactDigest, Attestation};

/// Canonical in-toto Statement v1 `_type` identifier.
pub const INTOTO_STATEMENT_TYPE: &str = "https://in-toto.io/Statement/v1";

/// Canonical DSSE `payloadType` for in-toto statements.
pub const INTOTO_PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";

/// Cutver gate attestation predicate type.
pub const GATE_PREDICATE_TYPE: &str = "https://cutver.dev/attestations/gate/v1";

/// Signature scheme identifier for offline DSSE-wrapped Ed25519 attestations.
pub const DSSE_ED25519_SCHEME: &str = "dsse-ed25519-v1";

/// Standard in-toto Statement v1 wrapping a [`GatePredicate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InTotoStatement {
    #[serde(rename = "_type")]
    pub statement_type: String,
    pub subject: Vec<InTotoSubject>,
    #[serde(rename = "predicateType")]
    pub predicate_type: String,
    pub predicate: GatePredicate,
}

/// One in-toto subject bound by name and digest map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InTotoSubject {
    pub name: String,
    pub digest: BTreeMap<String, String>,
}

/// Canonical gate predicate mirroring the signed fields of [`Attestation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatePredicate {
    pub gate: String,
    pub commit: String,
    pub conclusion: String,
    pub verified_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<ArtifactDigest>>,
}

/// DSSE v1.0.2 envelope carrying a base64-encoded payload and signatures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DsseEnvelope {
    #[serde(rename = "payloadType")]
    pub payload_type: String,
    pub payload: String,
    pub signatures: Vec<DsseSignature>,
}

/// One signature entry inside a [`DsseEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DsseSignature {
    pub keyid: String,
    pub sig: String,
}

/// Computes the exact DSSE v1.0.2 Pre-Authentication Encoding (PAE).
///
/// Format: `"DSSEv1 " + len(type) + " " + type + " " + len(payload) + " " + payload`.
pub fn dsse_pae(payload_type: &str, payload: &[u8]) -> Vec<u8> {
    let prefix = format!("DSSEv1 {} {} {} ", payload_type.len(), payload_type, payload.len());
    let mut pae = Vec::with_capacity(prefix.len() + payload.len());
    pae.extend_from_slice(prefix.as_bytes());
    pae.extend_from_slice(payload);
    pae
}

/// Projects an [`Attestation`] into an [`InTotoStatement`], binding both the Git commit
/// and every declared artifact SHA-256 digest in `subject`.
pub fn statement_from_attestation(attestation: &Attestation) -> InTotoStatement {
    let mut commit_digest = BTreeMap::new();
    let key = match attestation.commit.len() {
        64 => "sha256",
        _ => "gitCommit",
    };
    commit_digest.insert(key.to_string(), attestation.commit.to_ascii_lowercase());

    let mut subject = vec![InTotoSubject {
        name: format!("commit:{}", attestation.commit.to_ascii_lowercase()),
        digest: commit_digest,
    }];

    if let Some(artifacts) = &attestation.artifacts {
        for artifact in artifacts {
            let mut digest = BTreeMap::new();
            digest.insert("sha256".to_string(), artifact.sha256.to_ascii_lowercase());
            subject.push(InTotoSubject {
                name: artifact.filename.clone(),
                digest,
            });
        }
    }

    InTotoStatement {
        statement_type: INTOTO_STATEMENT_TYPE.to_string(),
        subject,
        predicate_type: GATE_PREDICATE_TYPE.to_string(),
        predicate: GatePredicate {
            gate: attestation.gate.to_string(),
            commit: attestation.commit.to_ascii_lowercase(),
            conclusion: attestation.conclusion.as_str().to_string(),
            verified_at: attestation.verified_at.clone(),
            run: attestation.run.clone(),
            package: attestation.package.clone(),
            timestamp: attestation.timestamp.clone(),
            artifacts: attestation.artifacts.clone(),
        },
    }
}
