//! #449 S2: `timestamp`, `artifacts` and `signature` are reserved on `Attestation`, each optional and
//! skipped when absent, so an attestation written by the binary as it stands today still parses and
//! re-serializes **byte-identically**.
//!
//! The fixtures under `tests/fixtures/attestations/` are real bytes: `cutver attest` (the `f4cfa89`
//! binary) wrote them against a fixture repository, and they are copied here verbatim. A stored record
//! is the only way "the files already on disk still read" is a fact rather than a hope — a fixture the
//! test regenerated with the code under test would prove nothing at all.
//!
//! The crypto half is deliberately absent: no scheme, no key, no verification, and no new line in
//! `tests/lean_dependency_graph.rs`. The reserved `signature` field is a shape a later phase fills in,
//! and it lives outside this crate so the lean graph keeps its promise.

use std::path::PathBuf;

use cutver::config::gates::{ArtifactDigest, Attestation, AttestationSignature};
use cutver::contract::Versioned;

/// One stored record, as the file spells it: the document plus the single trailing newline the
/// atomic write appends.
fn stored(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/attestations")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{} is a stored fixture: {error}", path.display()))
}

/// The record itself, without the file's trailing newline: `record` serializes the document and then
/// pushes the byte that makes the file a line.
///
/// `.gitattributes` marks these fixtures `-text` so git does not rewrite that ending, but a tree checked
/// out before the rule landed can still hand us CRLF — the first CI run on `windows-latest` proved it.
/// Failing on a developer's git configuration rather than on the contract would make this a nuisance
/// instead of a guard, so the comparison normalizes the file's line ending first.
fn document_of(stored: &str) -> String {
    stored.replace("\r\n", "\n").trim_end_matches('\n').to_string()
}

#[test]
fn an_attestation_written_before_the_fields_still_round_trips() {
    for name in ["ci-with-run.json", "security-without-run.json"] {
        let stored = stored(name);
        let body = document_of(&stored);
        let attestation: Attestation =
            serde_json::from_str(&body).unwrap_or_else(|error| panic!("{name} parses: {error}"));

        // The three reserved fields exist, and an existing record leaves all of them unset.
        assert!(attestation.timestamp.is_none(), "{name}");
        assert!(attestation.artifacts.is_none(), "{name}");
        assert!(attestation.signature.is_none(), "{name}");

        let reserialized = serde_json::to_string(&Versioned::new(&attestation)).expect("the record serializes");
        assert_eq!(
            reserialized, body,
            "{name} re-serializes to the bytes it was written with"
        );
    }
}

#[test]
fn the_reserved_fields_add_keys_only_when_they_carry_a_value() {
    let stored = stored("ci-with-run.json");
    let body = document_of(&stored);
    let mut attestation: Attestation = serde_json::from_str(&body).expect("the fixture parses");

    // Unset: the document is the one the fixture holds, key for key.
    assert_eq!(serde_json::to_string(&Versioned::new(&attestation)).unwrap(), body);

    attestation.timestamp = Some("2026-12-04T12:00:00Z".to_string());
    attestation.artifacts = Some(vec![ArtifactDigest {
        path: "dist/cutver-x86_64-unknown-linux-musl.tar.gz".to_string(),
        filename: "cutver-x86_64-unknown-linux-musl.tar.gz".to_string(),
        size: 4861234,
        sha256: "9f2c1e".to_string(),
    }]);
    attestation.signature = Some(AttestationSignature {
        scheme: "ssh-ed25519".to_string(),
        value: "AAAAC3NzaC1lZDI1NTE5AAAAI".to_string(),
    });

    assert_eq!(
        serde_json::to_string(&Versioned::new(&attestation)).unwrap(),
        concat!(
            r#"{"schemaVersion":1,"gate":"ci","commit":"7527f8e336980d47a58c69004e1213ec3bd760d3","#,
            r#""conclusion":"success","verified_at":"2026-12-04","run":"https://example.invalid/runs/1","#,
            r#""timestamp":"2026-12-04T12:00:00Z","#,
            r#""artifacts":[{"path":"dist/cutver-x86_64-unknown-linux-musl.tar.gz","#,
            r#""filename":"cutver-x86_64-unknown-linux-musl.tar.gz","size":4861234,"sha256":"9f2c1e"}],"#,
            r#""signature":{"scheme":"ssh-ed25519","value":"AAAAC3NzaC1lZDI1NTE5AAAAI"}}"#
        )
    );
}
