//! The recorded documents and the store they live in: one JSON object per gate.
//!
//! Reads are total on purpose (see [`read`]): the channel is data, so a file that does not parse is
//! "no attestation", never a crash in the middle of a release.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::name::{Conclusion, GateName};
use super::table::is_exemptible;
use crate::atomic::write_atomic;
use crate::config::types::Config;
use crate::contract::Versioned;
use crate::git::CommitSha;

/// One recorded verdict, exactly as the file spells it. Key order is the file's contract: the
/// document is written from this struct, never from a map.
///
/// The file opens with `schemaVersion`, which comes from the envelope and not from a field here: the
/// version is one number in one place ([`Versioned`]), and a field would be a second copy free to
/// drift from the surfaces that print the same record. A file written before the key existed has
/// none and still reads — see [`read`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attestation {
    /// What was verified.
    pub gate: GateName,
    /// For which commit, as the 40 (or 64) hex characters git prints.
    pub commit: String,
    /// With which conclusion.
    pub conclusion: Conclusion,
    /// And when: the UTC day the verdict was recorded, from the clock the changelog heading uses.
    pub verified_at: String,
    /// The run that produced the verdict, when the gate names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Package this attestation covers in independent multi-package mode; omitted for lockstep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// The instant the verdict was recorded, an RFC 3339 timestamp in UTC, when the record carries
    /// one. Reserved and inert (#449 S2): `verified_at` stays the UTC day every existing record
    /// spells, and nothing writes this yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// The artifacts the verdict covers, each with the digest that names it. Reserved and inert
    /// (#449 S2): nothing computes digests at attest time yet, and a record without them omits the
    /// key rather than spelling an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<ArtifactDigest>>,
    /// The signature over this record, when one is attached. Reserved and inert (#449 S2): this crate
    /// implements no scheme and verifies nothing, because signing lives outside it, where the lean
    /// dependency graph allows the crypto (`tests/lean_dependency_graph.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<AttestationSignature>,
}

impl Attestation {
    /// Whether this attestation answers for `commit`. Commit ids are hexadecimal, so the comparison
    /// ignores case instead of trusting the spelling a caller passed.
    pub fn covers(&self, commit: &str) -> bool {
        self.commit.eq_ignore_ascii_case(commit)
    }

    /// Whether this attestation answers for `(package, commit)` in independent release mode.
    pub fn covers_package(&self, commit: &str, package: Option<&str>) -> bool {
        self.covers(commit) && self.package.as_deref() == package
    }
}

/// One artifact a verdict covers, reserved ahead of the v1.0.0 freeze (#449 S2).
///
/// Nothing computes it yet: a release that attests its artifacts is a later phase, and the shape is
/// reserved now because adding a field to a serialized entry stays additive while changing what the
/// entry means after the freeze does not. `sha256` is the digest alone — the algorithm is in the
/// field's name, so a consumer never has to infer it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactDigest {
    /// The artifact, spelled relative to the workspace root with forward slashes.
    pub path: String,
    /// The name the artifact publishes under, when it differs from the file on disk.
    pub filename: String,
    /// The size in bytes the digest was computed over.
    pub size: u64,
    /// The digest itself, lowercase hexadecimal, as `sha256sum` prints it.
    pub sha256: String,
}

/// A signature over an attestation, reserved ahead of the v1.0.0 freeze (#449 S2).
///
/// Shape only. `scheme` names the algorithm so a verifier can refuse one it does not implement — the
/// envelope never carries a scheme it assumes — and `value` is the signature in the scheme's own
/// encoding. Reproducing an earlier signature byte for byte is not a promise: what a signature covers
/// and how it encodes belongs to the phase that implements it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestationSignature {
    /// The algorithm the signature is in, for example `ssh-ed25519` or `ed25519`.
    pub scheme: String,
    /// The signature, encoded the way that scheme encodes one.
    pub value: String,
}

/// A recorded verdict, plus where it landed.
#[derive(Debug)]
pub struct Recorded {
    pub attestation: Attestation,
    /// The file, spelled relative to the workspace root with forward slashes.
    pub path: String,
}

/// Why `cutver attest` could not record a verdict.
#[derive(Debug, Error)]
pub enum AttestError {
    #[error(
        "commit '{commit}' cannot be attested: {reason}\n  Where: `cutver gate attest`, before anything is written\n  Fix: pass the full commit the gate verified — the sha `git rev-parse HEAD` prints, not a tag, a branch or a short form — so the attestation can be matched against the release commit."
    )]
    InvalidCommit { commit: String, reason: String },
    #[error(
        "failed to write the attestation for gate '{gate}' to '{path}': {source}\n  Where: `cutver gate attest`, while recording the verdict\n  Fix: make '{dir}' writable and re-run. The write is atomic, so no partial attestation is left behind."
    )]
    Write {
        gate: String,
        path: String,
        dir: String,
        #[source]
        source: io::Error,
    },
}

/// The directory this workspace's attestations live in, resolved against the workspace root.
pub fn dir(config: &Config) -> PathBuf {
    let declared = Path::new(&config.gates.dir);
    if declared.is_absolute() {
        declared.to_path_buf()
    } else {
        config.root_dir.join(declared)
    }
}

/// The file one gate's attestation lives in.
pub fn path_of(config: &Config, gate: &GateName) -> PathBuf {
    dir(config).join(gate.file_name())
}

/// A path inside the workspace, as messages spell it: relative to the root, with forward slashes.
pub fn relative(config: &Config, path: &Path) -> String {
    let shown = path.strip_prefix(&config.root_dir).unwrap_or(path);
    shown.to_string_lossy().replace('\\', "/")
}

/// Records one verdict, creating the attestation directory when it does not exist yet.
///
/// The commit is parsed here, so a value that could never match a release commit is refused before
/// anything is written.
pub fn record(
    config: &Config,
    gate: &GateName,
    commit: &str,
    conclusion: Conclusion,
    run: Option<&str>,
) -> Result<Recorded, AttestError> {
    record_for_package(config, gate, commit, conclusion, run, None)
}

/// Optional metadata and signature fields attached when recording an attestation (ADR-0021).
#[derive(Debug, Clone, Default)]
pub struct RecordOptions<'a> {
    pub run: Option<&'a str>,
    pub package: Option<&'a str>,
    pub timestamp: Option<String>,
    pub artifacts: Option<Vec<ArtifactDigest>>,
    pub signature: Option<AttestationSignature>,
}

/// Formats a [`std::time::SystemTime`] as an RFC 3339 UTC instant (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn format_rfc3339_utc(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// Howard Hinnant's days-to-civil algorithm (inverse of civil-to-days since 1970-01-01).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Records one verdict optionally scoped to a workspace `package` (ADR-0017 Phase 3).
pub fn record_for_package(
    config: &Config,
    gate: &GateName,
    commit: &str,
    conclusion: Conclusion,
    run: Option<&str>,
    package: Option<&str>,
) -> Result<Recorded, AttestError> {
    record_with_options(
        config,
        gate,
        commit,
        conclusion,
        RecordOptions {
            run,
            package,
            ..RecordOptions::default()
        },
    )
}

/// Records one verdict with optional timestamp, artifact digests, and signature (ADR-0021).
pub fn record_with_options(
    config: &Config,
    gate: &GateName,
    commit: &str,
    conclusion: Conclusion,
    options: RecordOptions<'_>,
) -> Result<Recorded, AttestError> {
    let commit = CommitSha::parse(commit).map_err(|error| AttestError::InvalidCommit {
        commit: commit.to_string(),
        reason: match error {
            crate::git::Error::InvalidSha { reason, .. } => reason,
            other => other.to_string(),
        },
    })?;
    let attestation = Attestation {
        gate: gate.clone(),
        commit: commit.as_str().to_string(),
        conclusion,
        verified_at: crate::changelog::format_date(std::time::SystemTime::now()),
        run: options.run.map(str::to_string),
        package: options.package.map(str::to_string),
        timestamp: options.timestamp,
        artifacts: options.artifacts,
        signature: options.signature,
    };
    let path = path_of(config, gate);
    write(config, gate, &path, &attestation)?;
    Ok(Recorded {
        attestation,
        path: relative(config, &path),
    })
}

/// Writes one document into the gate channel, one file per gate, atomically.
///
/// The file is the versioned record, not the bare struct: it opens with the `schemaVersion` every
/// machine surface carries, so a consumer reading the channel can tell a shape it knows from one it
/// does not. The envelope adds the key and nothing else — the record's own keys keep their order, and
/// the version it writes is the one `attest --json` prints.
fn write(config: &Config, gate: &GateName, path: &Path, attestation: &Attestation) -> Result<(), AttestError> {
    let directory = dir(config);
    let failure = |source: io::Error| AttestError::Write {
        gate: gate.to_string(),
        path: relative(config, path),
        dir: relative(config, &directory),
        source,
    };
    fs::create_dir_all(&directory).map_err(failure)?;
    let mut bytes = serde_json::to_vec(&Versioned::new(attestation))
        .map_err(|error| failure(io::Error::other(error.to_string())))?;
    bytes.push(b'\n');
    write_atomic(path, &bytes).map_err(|source| failure(io::Error::other(source.to_string())))
}

/// The attestation recorded for `gate`, when this workspace carries one that parses and names the
/// same gate. Anything else — a missing file, a truncated document, a file that names another gate —
/// is "no attestation", never an error: a forged or damaged file must not crash a release, and it
/// cannot vouch for anything either.
///
/// A file with no `schemaVersion` is read too: the key was added after records already existed, so its
/// absence means the legacy shape — the record as it was written before the version — and refusing it
/// would turn a verdict that did vouch for the commit into "no attestation". The version is the
/// consumer's key, not a gate the reader fails closed on.
pub fn read(config: &Config, gate: &GateName) -> Option<Attestation> {
    let text = fs::read_to_string(path_of(config, gate)).ok()?;
    let attestation: Attestation = serde_json::from_str(&text).ok()?;
    (attestation.gate == *gate).then_some(attestation)
}

/// The directory `cutver publish` declares to the clean-tree guard (#326 S10).
///
/// An attestation is an input to the closing phase, not a change in the tree, so the directory it
/// lives in is exempt exactly like `--notes-file` is. [`is_exemptible`] refuses a declaration that
/// would cover the whole workspace, and the guard itself refuses a directory outside the root.
pub fn declared_input(config: &Config) -> Option<PathBuf> {
    if !is_exemptible(Path::new(&config.gates.dir)) {
        return None;
    }
    // Belt and braces: the configuration already rejects a `dir` that walks upwards, and the guard
    // already refuses a declared directory that is not strictly inside the workspace.
    let path = dir(config);
    path.starts_with(&config.root_dir).then_some(path)
}
