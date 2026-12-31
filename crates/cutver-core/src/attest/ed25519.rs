//! Offline pure-Rust Ed25519 signer and verifier over DSSE v1.0.2 + in-toto Statement v1.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::port::{
    AttestationError, AttestationSigner, AttestationVerifier, CheckVerdict, TrustRootProvider, VerificationPolicy,
    VerificationReport,
};
use super::statement::{
    DSSE_ED25519_SCHEME, DsseEnvelope, DsseSignature, GATE_PREDICATE_TYPE, INTOTO_PAYLOAD_TYPE, INTOTO_STATEMENT_TYPE,
    InTotoStatement, dsse_pae, statement_from_attestation,
};
use crate::config::gates::{ArtifactDigest, Attestation, AttestationSignature};

const KEY_PREFIX: &str = "ed25519:";
const SEED_PREFIX: &str = "ed25519-seed:";

/// Offline Ed25519 signer backed by a zeroized 32-byte seed.
pub struct Ed25519KeySigner {
    signing_key: SigningKey,
}

impl Ed25519KeySigner {
    /// Constructs a signer from a raw 32-byte seed wrapped in [`Zeroizing`].
    pub fn from_seed(seed: Zeroizing<[u8; 32]>) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(&seed),
        }
    }

    /// Parses a seed encoded as `ed25519-seed:<base64>`, base64, or 64-character hex.
    pub fn from_encoded_seed(raw: &str) -> Result<Self, AttestationError> {
        let trimmed = raw.trim();
        let body = trimmed.strip_prefix(SEED_PREFIX).unwrap_or(trimmed);
        let bytes = decode_32_bytes(body)?;
        Ok(Self::from_seed(bytes))
    }

    /// Loads and zeroizes an Ed25519 signing seed from disk.
    pub fn from_key_file(path: &Path) -> Result<Self, AttestationError> {
        let text = Zeroizing::new(fs::read_to_string(path)?);
        Self::from_encoded_seed(&text)
    }

    fn key_id(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.signing_key.verifying_key().as_bytes());
        format_hex(&hasher.finalize()[..8])
    }
}

impl AttestationSigner for Ed25519KeySigner {
    fn public_key_encoded(&self) -> String {
        format!(
            "{KEY_PREFIX}{}",
            BASE64.encode(self.signing_key.verifying_key().as_bytes())
        )
    }

    fn sign_attestation(&self, attestation: &Attestation) -> Result<AttestationSignature, AttestationError> {
        let statement = statement_from_attestation(attestation);
        let payload = serde_json::to_vec(&statement).map_err(|e| AttestationError::InvalidEnvelope(e.to_string()))?;
        let pae = dsse_pae(INTOTO_PAYLOAD_TYPE, &payload);
        let signature = self.signing_key.sign(&pae);
        let envelope = DsseEnvelope {
            payload_type: INTOTO_PAYLOAD_TYPE.to_string(),
            payload: BASE64.encode(&payload),
            signatures: vec![DsseSignature {
                keyid: self.key_id(),
                sig: BASE64.encode(signature.to_bytes()),
            }],
        };
        let value = serde_json::to_string(&envelope).map_err(|e| AttestationError::InvalidEnvelope(e.to_string()))?;
        Ok(AttestationSignature {
            scheme: DSSE_ED25519_SCHEME.to_string(),
            value,
        })
    }
}

/// Offline verifier enforcing Integrity and Compliance with zero network access.
#[derive(Debug, Default, Clone, Copy)]
pub struct OfflineAttestationVerifier;

impl AttestationVerifier for OfflineAttestationVerifier {
    fn verify(
        &self,
        attestation: &Attestation,
        policy: &VerificationPolicy,
        trust_root: &dyn TrustRootProvider,
    ) -> Result<VerificationReport, AttestationError> {
        let keys = parse_trusted_keys(&trust_root.trusted_public_keys()?)?;
        let integrity = verify_integrity(attestation, &policy.trust.require_signed, &keys);
        let compliance = verify_compliance(attestation, policy);
        let freshness = CheckVerdict::skipped("offline verification only; online freshness requires attest-sigstore");
        Ok(VerificationReport {
            gate: attestation.gate.to_string(),
            integrity,
            compliance,
            freshness,
        })
    }
}

/// Computes SHA-256 [`ArtifactDigest`] entries for workspace-relative artifact files.
pub fn compute_artifact_digests(root_dir: &Path, paths: &[PathBuf]) -> Result<Vec<ArtifactDigest>, AttestationError> {
    let mut digests = Vec::with_capacity(paths.len());
    for raw in paths {
        let full = if raw.is_absolute() {
            raw.clone()
        } else {
            root_dir.join(raw)
        };
        let bytes = fs::read(&full)?;
        let size = bytes.len() as u64;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let sha256 = format_hex(&hasher.finalize());
        let rel = full
            .strip_prefix(root_dir)
            .unwrap_or(&full)
            .to_string_lossy()
            .replace('\\', "/");
        let filename = full
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| rel.clone());
        digests.push(ArtifactDigest {
            path: rel,
            filename,
            size,
            sha256,
        });
    }
    Ok(digests)
}

fn verify_integrity(attestation: &Attestation, require_signed: &bool, keys: &[VerifyingKey]) -> CheckVerdict {
    let Some(sig) = &attestation.signature else {
        if *require_signed {
            return CheckVerdict::fail("attestation is unsigned while `[gates.trust]` requires a signature");
        }
        return CheckVerdict::pass("unsigned attestation allowed by policy");
    };
    if sig.scheme != DSSE_ED25519_SCHEME {
        return CheckVerdict::fail(format!(
            "unsupported signature scheme '{}'; expected '{DSSE_ED25519_SCHEME}'",
            sig.scheme
        ));
    }
    if keys.is_empty() {
        return CheckVerdict::fail("no trusted public keys configured under `[gates.trust] public_keys`");
    }
    match verify_dsse_signature(attestation, sig, keys) {
        Ok(()) => CheckVerdict::pass("valid DSSE Ed25519 signature over matching in-toto statement"),
        Err(reason) => CheckVerdict::fail(reason),
    }
}

fn verify_dsse_signature(
    attestation: &Attestation,
    sig: &AttestationSignature,
    keys: &[VerifyingKey],
) -> Result<(), String> {
    let envelope: DsseEnvelope =
        serde_json::from_str(&sig.value).map_err(|e| format!("invalid DSSE envelope JSON: {e}"))?;
    if envelope.payload_type != INTOTO_PAYLOAD_TYPE {
        return Err(format!("unexpected DSSE payloadType '{}'", envelope.payload_type));
    }
    let payload = BASE64
        .decode(envelope.payload.trim())
        .map_err(|e| format!("invalid DSSE base64 payload: {e}"))?;
    let pae = dsse_pae(&envelope.payload_type, &payload);
    if !matches_any_key(&envelope.signatures, &pae, keys) {
        return Err("no DSSE signature verified against trusted public keys".to_string());
    }
    let statement: InTotoStatement =
        serde_json::from_slice(&payload).map_err(|e| format!("invalid in-toto statement JSON: {e}"))?;
    verify_statement_matches(&statement, attestation)
}

fn matches_any_key(signatures: &[DsseSignature], pae: &[u8], keys: &[VerifyingKey]) -> bool {
    for entry in signatures {
        let Ok(raw_sig) = BASE64.decode(entry.sig.trim()) else {
            continue;
        };
        let Ok(sig_bytes) = <[u8; 64]>::try_from(raw_sig.as_slice()) else {
            continue;
        };
        let signature = Signature::from_bytes(&sig_bytes);
        if keys.iter().any(|key| key.verify(pae, &signature).is_ok()) {
            return true;
        }
    }
    false
}

fn verify_statement_matches(statement: &InTotoStatement, attestation: &Attestation) -> Result<(), String> {
    if statement.statement_type != INTOTO_STATEMENT_TYPE {
        return Err(format!("unexpected statement _type '{}'", statement.statement_type));
    }
    if statement.predicate_type != GATE_PREDICATE_TYPE {
        return Err(format!("unexpected predicateType '{}'", statement.predicate_type));
    }
    let expected = statement_from_attestation(attestation);
    if statement != &expected {
        return Err("signed in-toto statement does not match outer attestation fields".to_string());
    }
    Ok(())
}

fn verify_compliance(attestation: &Attestation, policy: &VerificationPolicy) -> CheckVerdict {
    if !attestation.covers(&policy.expected_commit) {
        return CheckVerdict::fail(format!(
            "commit mismatch: attested {}, expected {}",
            attestation.commit, policy.expected_commit
        ));
    }
    if !attestation.conclusion.passed() {
        return CheckVerdict::fail(format!("gate conclusion is '{}'", attestation.conclusion.as_str()));
    }
    if attestation.package.as_deref() != policy.expected_package.as_deref() {
        return CheckVerdict::fail("attestation package scope does not match target package");
    }
    if let Err(reason) = verify_max_age(attestation, policy.trust.max_age_seconds, policy.now_unix) {
        return CheckVerdict::fail(reason);
    }
    if let Err(reason) = verify_artifacts_on_disk(&policy.root_dir, attestation.artifacts.as_deref()) {
        return CheckVerdict::fail(reason);
    }
    CheckVerdict::pass("commit, conclusion, package, age, and artifacts satisfy policy")
}

fn verify_max_age(attestation: &Attestation, max_age: Option<u64>, now_unix: u64) -> Result<(), String> {
    let Some(limit) = max_age else {
        return Ok(());
    };
    let Some(raw_ts) = attestation.timestamp.as_deref() else {
        return Err("missing RFC 3339 `timestamp` required by `max_age_seconds`".to_string());
    };
    let attested_unix = parse_rfc3339_utc_unix(raw_ts)?;
    if now_unix.saturating_sub(attested_unix) > limit {
        return Err(format!(
            "attestation timestamp '{raw_ts}' exceeds max_age_seconds={limit}"
        ));
    }
    Ok(())
}

fn verify_artifacts_on_disk(root_dir: &Path, artifacts: Option<&[ArtifactDigest]>) -> Result<(), String> {
    let Some(list) = artifacts else {
        return Ok(());
    };
    for artifact in list {
        let full = root_dir.join(&artifact.path);
        let bytes = fs::read(&full).map_err(|e| format!("failed to read artifact '{}': {e}", artifact.path))?;
        if bytes.len() as u64 != artifact.size {
            return Err(format!(
                "artifact '{}' size mismatch: expected {}, got {}",
                artifact.path,
                artifact.size,
                bytes.len()
            ));
        }
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = format_hex(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(&artifact.sha256) {
            return Err(format!(
                "artifact '{}' sha256 mismatch: expected {}, got {actual}",
                artifact.path, artifact.sha256
            ));
        }
    }
    Ok(())
}

fn parse_trusted_keys(raw_keys: &[String]) -> Result<Vec<VerifyingKey>, AttestationError> {
    raw_keys
        .iter()
        .map(|raw| {
            let trimmed = raw.trim();
            let body = trimmed.strip_prefix(KEY_PREFIX).unwrap_or(trimmed);
            let bytes = decode_32_bytes(body)?;
            VerifyingKey::from_bytes(&bytes).map_err(|e| AttestationError::InvalidKey(e.to_string()))
        })
        .collect()
}

fn decode_32_bytes(encoded: &str) -> Result<Zeroizing<[u8; 32]>, AttestationError> {
    if encoded.len() == 64 && encoded.bytes().all(|b| b.is_ascii_hexdigit()) {
        let mut buf = Zeroizing::new([0u8; 32]);
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = u8::from_str_radix(&encoded[i * 2..i * 2 + 2], 16)
                .map_err(|e| AttestationError::InvalidKey(e.to_string()))?;
        }
        return Ok(buf);
    }
    let decoded = Zeroizing::new(
        BASE64
            .decode(encoded)
            .map_err(|e| AttestationError::InvalidKey(format!("expected base64 or 64-hex key: {e}")))?,
    );
    let array: [u8; 32] = decoded
        .as_slice()
        .try_into()
        .map_err(|_| AttestationError::InvalidKey("ed25519 key material must be exactly 32 bytes".to_string()))?;
    Ok(Zeroizing::new(array))
}

fn format_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Parses a UTC RFC 3339 timestamp (`YYYY-MM-DDTHH:MM:SSZ`) into Unix epoch seconds.
fn parse_rfc3339_utc_unix(raw: &str) -> Result<u64, String> {
    let trimmed = raw
        .strip_suffix('Z')
        .ok_or_else(|| format!("timestamp '{raw}' must end in 'Z' (UTC)"))?;
    let (date, time) = trimmed
        .split_once('T')
        .ok_or_else(|| format!("invalid RFC 3339 timestamp '{raw}'"))?;
    let d: Vec<i64> = date.split('-').filter_map(|p| p.parse().ok()).collect();
    let t: Vec<u64> = time.split(':').filter_map(|p| p.parse().ok()).collect();
    if d.len() != 3 || t.len() != 3 {
        return Err(format!("invalid RFC 3339 timestamp '{raw}'"));
    }
    let days = days_from_civil(d[0], d[1] as u32, d[2] as u32);
    if days < 0 {
        return Err(format!("timestamp '{raw}' predates Unix epoch"));
    }
    Ok(days as u64 * 86_400 + t[0] * 3_600 + t[1] * 60 + t[2])
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}
