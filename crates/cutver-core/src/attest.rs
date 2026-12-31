//! Hexagonal gate attestation signing, verification, and trust-root ports (ADR-0021, #561).
//!
//! Pure Rust and `#![forbid(unsafe_code)]`. `default = []` keeps this module free of cryptographic
//! dependencies; enabling `--features attest-verify` unlocks offline in-toto Statement v1 +
//! DSSE v1.0.2 + Ed25519 verification and signing with zero C, OpenSSL, or `aws-lc-rs` crates.

#![forbid(unsafe_code)]

#[cfg(feature = "attest-verify")]
mod ed25519;
mod port;
mod statement;

#[cfg(feature = "attest-verify")]
pub use ed25519::{Ed25519KeySigner, OfflineAttestationVerifier, compute_artifact_digests};
pub use port::{
    AttestationError, AttestationSigner, AttestationVerifier, CheckVerdict, ConfigTrustRootProvider, TrustRootProvider,
    VerdictStatus, VerificationPolicy, VerificationReport, verify_attestation_with_policy,
};
pub use statement::{
    DSSE_ED25519_SCHEME, DsseEnvelope, DsseSignature, GATE_PREDICATE_TYPE, GatePredicate, INTOTO_PAYLOAD_TYPE,
    INTOTO_STATEMENT_TYPE, InTotoStatement, InTotoSubject, dsse_pae, statement_from_attestation,
};
