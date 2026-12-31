//! Security and fail-closed contract tests for `AttestationPort` and `attest-verify` (ADR-0021, #561).

use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn attest_module_forbids_unsafe_code_and_avoids_c_crypto_crates() {
    let attest_root = repo_root().join("crates/cutver-core/src/attest.rs");
    let facade = fs::read_to_string(&attest_root).expect("attest.rs readable");
    assert!(
        facade.contains("#![forbid(unsafe_code)]"),
        "attest facade must forbid unsafe code"
    );

    let ed25519 = fs::read_to_string(repo_root().join("crates/cutver-core/src/attest/ed25519.rs"))
        .expect("attest/ed25519.rs readable");
    assert!(
        ed25519.contains("#![forbid(unsafe_code)]"),
        "attest ed25519 adapter must forbid unsafe code"
    );

    let core_manifest =
        fs::read_to_string(repo_root().join("crates/cutver-core/Cargo.toml")).expect("cutver-core Cargo.toml readable");
    for forbidden in ["aws-lc-rs", "openssl-sys", "curl-sys"] {
        assert!(
            !core_manifest.contains(forbidden),
            "cutver-core must not depend on C crate `{forbidden}`"
        );
    }
}

#[cfg(not(feature = "attest-verify"))]
#[test]
fn verifying_gates_trust_without_feature_fails_closed() {
    use cutver::attest::{AttestationError, VerificationPolicy, verify_attestation_with_policy};
    use cutver::config::gates::{Attestation, Conclusion, GateName, GatesTrust};

    let attestation = Attestation {
        gate: GateName::parse("ci").unwrap(),
        commit: "a".repeat(40),
        conclusion: Conclusion::Success,
        verified_at: "2026-12-31".to_string(),
        run: None,
        package: None,
        timestamp: Some("2026-12-31T00:00:00Z".to_string()),
        artifacts: None,
        signature: None,
    };
    let policy = VerificationPolicy {
        expected_commit: "a".repeat(40),
        expected_package: None,
        root_dir: repo_root(),
        now_unix: 1_800_000_000,
        trust: GatesTrust {
            require_signed: true,
            issuer: None,
            workflow_ref: None,
            public_keys: vec!["ed25519:AAAA".to_string()],
            max_age_seconds: None,
            trust_root_path: None,
        },
    };
    let err = verify_attestation_with_policy(&attestation, &policy).expect_err("must fail closed");
    assert!(matches!(
        err,
        AttestationError::FeatureRequired {
            feature: "attest-verify",
            ..
        }
    ));
}

#[cfg(feature = "attest-verify")]
mod with_feature {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    use cutver::attest::{
        AttestationSigner, Ed25519KeySigner, VerdictStatus, VerificationPolicy, compute_artifact_digests,
        verify_attestation_with_policy,
    };
    use cutver::config::gates::{Attestation, AttestationSignature, Conclusion, GateName, GatesTrust};
    use zeroize::Zeroizing;

    fn signer(byte: u8) -> Ed25519KeySigner {
        Ed25519KeySigner::from_seed(Zeroizing::new([byte; 32]))
    }

    fn sample_attestation(root: &std::path::Path, commit: &str, signer: &Ed25519KeySigner) -> Attestation {
        let artifact_path = root.join("dist.tar.gz");
        fs::write(&artifact_path, b"release-bytes").unwrap();
        let artifacts = compute_artifact_digests(root, &[PathBuf::from("dist.tar.gz")]).unwrap();
        let mut att = Attestation {
            gate: GateName::parse("ci").unwrap(),
            commit: commit.to_string(),
            conclusion: Conclusion::Success,
            verified_at: "2026-12-31".to_string(),
            run: Some("https://ci.example/1".to_string()),
            package: None,
            timestamp: Some("2026-12-31T00:00:00Z".to_string()),
            artifacts: Some(artifacts),
            signature: None,
        };
        att.signature = Some(signer.sign_attestation(&att).unwrap());
        att
    }

    fn policy(root: &std::path::Path, commit: &str, pub_key: String, max_age: Option<u64>) -> VerificationPolicy {
        VerificationPolicy {
            expected_commit: commit.to_string(),
            expected_package: None,
            root_dir: root.to_path_buf(),
            now_unix: 1_798_675_260, // 2026-12-31T00:01:00Z
            trust: GatesTrust {
                require_signed: true,
                issuer: None,
                workflow_ref: None,
                public_keys: vec![pub_key],
                max_age_seconds: max_age,
                trust_root_path: None,
            },
        }
    }

    #[test]
    fn valid_signed_attestation_passes_integrity_and_compliance() {
        let dir = tempfile::tempdir().unwrap();
        let commit = "a".repeat(40);
        let key = signer(7);
        let att = sample_attestation(dir.path(), &commit, &key);
        let report =
            verify_attestation_with_policy(&att, &policy(dir.path(), &commit, key.public_key_encoded(), Some(300)))
                .unwrap();

        assert!(report.passed());
        assert_eq!(report.integrity.status, VerdictStatus::Pass);
        assert_eq!(report.compliance.status, VerdictStatus::Pass);
        assert_eq!(report.freshness.status, VerdictStatus::Skipped);
    }

    #[test]
    fn tampered_fields_wrong_key_bad_scheme_artifact_swap_and_expiry_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        let commit = "b".repeat(40);
        let key = signer(9);
        let other = signer(11);
        let att = sample_attestation(dir.path(), &commit, &key);

        // Wrong key fails integrity.
        let wrong_key =
            verify_attestation_with_policy(&att, &policy(dir.path(), &commit, other.public_key_encoded(), None))
                .unwrap();
        assert_eq!(wrong_key.integrity.status, VerdictStatus::Fail);
        assert!(!wrong_key.passed());

        // Tampered conclusion fails integrity and compliance.
        let mut tampered = att.clone();
        tampered.conclusion = Conclusion::Failure;
        let bad_conclusion =
            verify_attestation_with_policy(&tampered, &policy(dir.path(), &commit, key.public_key_encoded(), None))
                .unwrap();
        assert_eq!(bad_conclusion.integrity.status, VerdictStatus::Fail);
        assert_eq!(bad_conclusion.compliance.status, VerdictStatus::Fail);

        // Unknown scheme fails integrity.
        let mut bad_scheme = att.clone();
        bad_scheme.signature = Some(AttestationSignature {
            scheme: "unknown-v9".to_string(),
            value: "{}".to_string(),
        });
        let scheme_report = verify_attestation_with_policy(
            &bad_scheme,
            &policy(dir.path(), &commit, key.public_key_encoded(), None),
        )
        .unwrap();
        assert_eq!(scheme_report.integrity.status, VerdictStatus::Fail);

        // Expired max_age_seconds fails compliance.
        let mut expired_pol = policy(dir.path(), &commit, key.public_key_encoded(), Some(10));
        expired_pol.now_unix += 60;
        let expired = verify_attestation_with_policy(&att, &expired_pol).unwrap();
        assert_eq!(expired.compliance.status, VerdictStatus::Fail);

        // Artifact swap on disk fails compliance.
        fs::write(dir.path().join("dist.tar.gz"), b"tampered-bytes").unwrap();
        let swapped =
            verify_attestation_with_policy(&att, &policy(dir.path(), &commit, key.public_key_encoded(), None)).unwrap();
        assert_eq!(swapped.compliance.status, VerdictStatus::Fail);
    }

    #[test]
    fn cli_gate_attest_sign_and_verify_json_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let key = signer(21);
        let seed_hex: String = [21u8; 32].iter().map(|b| format!("{b:02x}")).collect();
        fs::write(root.join("key.seed"), seed_hex).unwrap();
        fs::write(root.join("artifact.bin"), b"payload-v1").unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        fs::write(
            root.join("cutver.toml"),
            format!(
                "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n\n[gates]\nrequire = [\"ci\"]\n\n[gates.trust]\npublic_keys = [\"{}\"]\n",
                key.public_key_encoded()
            ),
        )
        .unwrap();

        let commit = "c".repeat(40);
        let bin = env!("CARGO_BIN_EXE_cutver");
        let attest_out = Command::new(bin)
            .current_dir(root)
            .args([
                "gate",
                "attest",
                "ci",
                "--commit",
                &commit,
                "--conclusion",
                "success",
                "--sign-key",
                "key.seed",
                "--artifact",
                "artifact.bin",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(
            attest_out.status.success(),
            "gate attest failed: {}",
            String::from_utf8_lossy(&attest_out.stderr)
        );

        let verify_out = Command::new(bin)
            .current_dir(root)
            .args(["gate", "verify", "ci", "--commit", &commit, "--json"])
            .output()
            .unwrap();
        assert!(
            verify_out.status.success(),
            "gate verify failed: {}",
            String::from_utf8_lossy(&verify_out.stderr)
        );
        let parsed: serde_json::Value = serde_json::from_slice(&verify_out.stdout).unwrap();
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["reports"][0]["integrity"]["status"], "pass");
        assert_eq!(parsed["reports"][0]["compliance"]["status"], "pass");
        assert_eq!(parsed["reports"][0]["freshness"]["status"], "skipped");
    }
}
