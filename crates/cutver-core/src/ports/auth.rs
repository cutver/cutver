//! Cryptographic `PlanDigest -> PlannedAction -> AuthorizedPlan` type-state (ADR-0010, ADR-0023).
//!
//! Uses a self-contained, `#![forbid(unsafe_code)]`, zero-dependency FIPS 180-4 SHA-256
//! implementation so `default = []` stays lean while digests remain cryptographically bound.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Lowercase 64-character SHA-256 digest binding human or CI approval to an exact plan.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PlanDigest(String);

impl PlanDigest {
    /// Computes the SHA-256 digest of `bytes`.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(sha256_hex(bytes))
    }

    /// Parses and validates a 64-character lowercase hexadecimal SHA-256 digest.
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let trimmed = raw.trim();
        if trimmed.len() != 64
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("plan digest must be 64 lowercase hexadecimal characters");
        }
        Ok(Self(trimmed.to_string()))
    }
}

impl TryFrom<String> for PlanDigest {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<PlanDigest> for String {
    fn from(value: PlanDigest) -> Self {
        value.0
    }
}

impl AsRef<str> for PlanDigest {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PlanDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Immutable binding between a computed plan, repository root, and `HEAD` commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanBinding {
    pub operation: String,
    pub repo_root: PathBuf,
    pub head_sha: String,
    pub payload_digest: PlanDigest,
}

/// Error returned when authorization fails to match the computed plan or repository state.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AuthorizationError {
    #[error("plan digest mismatch: approved '{expected}', computed '{actual}'")]
    DigestMismatch { expected: String, actual: String },
    #[error("repository HEAD drifted from planned '{planned}' to '{current}'")]
    HeadDrifted { planned: String, current: String },
}

/// Unapproved plan that must pass [`Self::authorize`] before mutation.
#[derive(Debug, Clone)]
pub struct PlannedAction<T> {
    payload: T,
    binding: PlanBinding,
    digest: PlanDigest,
}

impl<T> PlannedAction<T> {
    /// Creates a new planned action and computes its canonical SHA-256 [`PlanDigest`].
    pub fn new(
        operation: impl Into<String>,
        repo_root: PathBuf,
        head_sha: impl Into<String>,
        payload_bytes: &[u8],
        payload: T,
    ) -> Self {
        let operation = operation.into();
        let head_sha = head_sha.into();
        let payload_digest = PlanDigest::from_bytes(payload_bytes);
        let canonical = format!(
            "{operation}\0{}\0{head_sha}\0{payload_digest}",
            repo_root.to_string_lossy().replace('\\', "/")
        );
        let digest = PlanDigest::from_bytes(canonical.as_bytes());
        Self {
            payload,
            binding: PlanBinding {
                operation,
                repo_root,
                head_sha,
                payload_digest,
            },
            digest,
        }
    }

    pub fn payload(&self) -> &T {
        &self.payload
    }

    pub fn binding(&self) -> &PlanBinding {
        &self.binding
    }

    pub fn digest(&self) -> &PlanDigest {
        &self.digest
    }

    /// Consumes the planned action and mints an [`AuthorizedPlan`] only if both digest and `HEAD` match.
    pub fn authorize(
        self,
        approved_digest: &PlanDigest,
        current_head_sha: &str,
    ) -> Result<AuthorizedPlan<T>, AuthorizationError> {
        if self.digest != *approved_digest {
            return Err(AuthorizationError::DigestMismatch {
                expected: approved_digest.to_string(),
                actual: self.digest.to_string(),
            });
        }
        if !self.binding.head_sha.eq_ignore_ascii_case(current_head_sha) {
            return Err(AuthorizationError::HeadDrifted {
                planned: self.binding.head_sha,
                current: current_head_sha.to_string(),
            });
        }
        Ok(AuthorizedPlan {
            payload: self.payload,
            binding: self.binding,
            digest: self.digest,
        })
    }
}

/// Type-state token proving a plan matched its approved digest and repository `HEAD`.
#[derive(Debug, Clone)]
pub struct AuthorizedPlan<T> {
    payload: T,
    binding: PlanBinding,
    digest: PlanDigest,
}

impl<T> AuthorizedPlan<T> {
    pub fn digest(&self) -> &PlanDigest {
        &self.digest
    }

    pub fn binding(&self) -> &PlanBinding {
        &self.binding
    }

    pub fn payload(&self) -> &T {
        &self.payload
    }

    pub fn into_inner(self) -> (T, PlanBinding) {
        (self.payload, self.binding)
    }
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

/// Pure-Rust FIPS 180-4 SHA-256 returning a 64-character lowercase hex digest.
pub(crate) fn sha256_hex(input: &[u8]) -> String {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut padded = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        compress_block(&mut state, chunk);
    }
    let mut hex = String::with_capacity(64);
    for word in state {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

fn compress_block(state: &mut [u32; 8], chunk: &[u8]) {
    let mut w = [0u32; 64];
    for (i, word) in chunk.chunks_exact(4).enumerate() {
        w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (dst, val) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *dst = dst.wrapping_add(val);
    }
}
