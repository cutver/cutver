//! Contract tests for `cutver-core::ports`, `PolicyEngine`, and `CutverEngine` (ADR-0023).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use cutver_core::bump::BumpLevel;
use cutver_core::config::Config;
use cutver_core::contract::{CancellationToken, VecEventSink};
use cutver_core::engine::{CutverEngine, EngineError, FreezeWindow, PolicyContext, PolicyEngine, PolicyRules};
use cutver_core::policy::Outcome;
use cutver_core::ports::{
    AuthorizationError, Clock, EnginePorts, EnvSecretProvider, FixedClock, ForgePort, ForgeReleaseRequest, LockError,
    OsWorkspaceFs, OverlayWorkspaceFs, PlanDigest, PlannedAction, PublishArtifactRequest, PublisherPort,
    SecretProvider, SecretValue, StaticSecretProvider, UnconfiguredForgePort, UnconfiguredPublisherPort, WorkspaceFs,
    WorkspaceLock,
};
use semver::Version;

fn run_git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .expect("git must be installed");
    assert!(status.success(), "git {args:?} failed");
}

fn setup_repo() -> (tempfile::TempDir, Config) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    run_git(root, &["init", "-b", "main", "-q"]);
    run_git(root, &["config", "user.name", "Alice"]);
    run_git(root, &["config", "user.email", "alice@example.com"]);

    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    )
    .expect("write Cargo.toml");
    fs::write(
        root.join("cutver.toml"),
        "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\nprimary = true\n\n[changelog]\npath = \"CHANGELOG.md\"\n\n[git]\ntag_prefix = \"v\"\nrequire_clean_tree = true\n",
    )
    .expect("write cutver.toml");
    fs::write(root.join("CHANGELOG.md"), "# Changelog\n\n## v1.0.0\n\n- init\n").expect("write CHANGELOG.md");
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "chore: init", "-q"]);
    run_git(root, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);

    fs::write(root.join("lib.rs"), "pub fn run() {}\n").expect("write lib.rs");
    run_git(root, &["add", "lib.rs"]);
    run_git(root, &["commit", "-m", "feat: add run", "-q"]);

    let cfg = cutver_core::config::load(&root.join("cutver.toml")).expect("load config");
    (dir, cfg)
}

#[test]
fn sha256_plan_digest_matches_nist_vectors_and_rejects_tamper_or_drift() {
    assert_eq!(
        PlanDigest::from_bytes(b"").as_ref(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        PlanDigest::from_bytes(b"abc").as_ref(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(PlanDigest::parse("not-hex").is_err());

    let planned = PlannedAction::new("release.plan", PathBuf::from("/repo"), "aaa111", b"{}", 42u32);
    let digest = planned.digest().clone();
    let wrong = PlanDigest::from_bytes(b"other");

    let err = planned.clone().authorize(&wrong, "aaa111").expect_err("wrong digest");
    assert!(matches!(err, AuthorizationError::DigestMismatch { .. }));

    let drift = planned.clone().authorize(&digest, "bbb222").expect_err("drifted head");
    assert!(matches!(drift, AuthorizationError::HeadDrifted { .. }));

    let authorized = planned.authorize(&digest, "aaa111").expect("valid auth");
    assert_eq!(*authorized.payload(), 42);
}

#[test]
fn overlay_fs_produces_unified_diff_without_mutating_disk() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("Cargo.toml");
    fs::write(&file, "[package]\nversion = \"1.0.0\"\n").expect("write");

    let overlay = OverlayWorkspaceFs::new(Arc::new(OsWorkspaceFs));
    overlay
        .write_atomic(&file, "[package]\nversion = \"1.1.0\"\n")
        .expect("stage");

    assert_eq!(overlay.staged_paths(), vec![file.clone()]);
    let diffs = overlay.unified_diffs().expect("diffs");
    assert_eq!(diffs.len(), 1);
    assert!(diffs[0].unified.contains("-version = \"1.0.0\""));
    assert!(diffs[0].unified.contains("+version = \"1.1.0\""));
    assert!(
        fs::read_to_string(&file).expect("read").contains("1.0.0"),
        "overlay must never modify disk"
    );
}

#[test]
fn clock_secrets_remote_ports_and_workspace_lock_behave_fail_closed() {
    let clock = FixedClock::from_unix_secs(1_700_000_000);
    assert_eq!(clock.date_ymd(), "2023-11-14");
    assert_eq!(clock.rfc3339_utc(), "2023-11-14T22:13:20Z");

    let secret = SecretValue::new("super-secret-token");
    assert_eq!(format!("{secret:?}"), "SecretValue([REDACTED])");
    assert_eq!(secret.expose(), "super-secret-token");

    let env_secrets = EnvSecretProvider::with_allowlist(["CUTVER_ALLOWED_TEST_KEY".to_string()]);
    assert!(env_secrets.allows("CUTVER_ALLOWED_TEST_KEY"));
    assert!(env_secrets.resolve("PATH").is_none());

    let static_secrets = StaticSecretProvider::new(BTreeMap::from([("TOKEN".into(), "abc".into())]));
    assert_eq!(static_secrets.resolve("TOKEN").expect("secret").expose(), "abc");

    assert!(
        UnconfiguredForgePort
            .publish_release(&ForgeReleaseRequest {
                tag: "v1.0.0".into(),
                title: "v1.0.0".into(),
                notes: "".into(),
                draft: false,
                prerelease: false,
            })
            .is_err()
    );
    assert!(
        UnconfiguredPublisherPort
            .publish_artifact(&PublishArtifactRequest {
                package: None,
                version: "1.0.0".into(),
                dry_run: true,
            })
            .is_err()
    );

    let lock_dir = tempfile::tempdir().expect("lock dir");
    let l1 = WorkspaceLock::with_lock_dir(lock_dir.path().to_path_buf());
    let l2 = WorkspaceLock::with_lock_dir(lock_dir.path().to_path_buf());
    let root = PathBuf::from("/cutver-lock-test-repo");
    let g1 = l1.try_acquire(root.clone(), "bump").expect("first lock");
    let err = l2.try_acquire(root.clone(), "apply").expect_err("second lock busy");
    assert!(matches!(err, LockError::Busy { .. }));
    drop(g1);
    assert!(l2.try_acquire(root, "apply").is_ok());
}

#[test]
fn policy_engine_evaluates_all_rules() {
    let engine = PolicyEngine::new(PolicyRules {
        allowed_branches: BTreeMap::from([("stable".into(), vec!["main".into()])]),
        freeze_windows: vec![FreezeWindow {
            name: "holidays".into(),
            start_utc: "2026-12-20T00:00:00Z".into(),
            end_utc: "2026-12-31T23:59:59Z".into(),
        }],
        min_gates: 2,
        require_signed_commits: true,
        require_signed_tags: true,
    });

    let bad = engine.evaluate(&PolicyContext {
        channel: "stable".into(),
        branch: "feature/x".into(),
        now_rfc3339_utc: "2026-12-25T12:00:00Z".into(),
        attested_gates: 1,
        commit_signed: false,
        tag_signed: false,
    });
    assert!(!bad.ok);
    assert_eq!(bad.verdicts.iter().filter(|v| v.outcome == Outcome::Refused).count(), 5);

    let good = engine.evaluate(&PolicyContext {
        channel: "stable".into(),
        branch: "main".into(),
        now_rfc3339_utc: "2027-01-05T12:00:00Z".into(),
        attested_gates: 2,
        commit_signed: true,
        tag_signed: true,
    });
    assert!(good.ok);
}

#[test]
fn cutver_engine_plans_diagnoses_diffs_and_emits_monotonic_events() {
    let (_dir, cfg) = setup_repo();
    let sink = Arc::new(VecEventSink::new());
    let ports = EnginePorts::system()
        .with_clock(Arc::new(FixedClock::from_unix_secs(1_700_000_000)))
        .with_events(sink.clone());
    let engine = CutverEngine::new(ports, PolicyEngine::default());

    let planned = engine
        .plan_release(&cfg, BumpLevel::Minor, None, None, None)
        .expect("plan");
    assert_eq!(planned.payload().target_tag, "v1.1.0");

    let cancel = CancellationToken::new();
    cancel.cancel();
    let cancelled = engine
        .plan_release(&cfg, BumpLevel::Minor, None, None, Some(&cancel))
        .expect_err("cancelled");
    assert!(matches!(cancelled, EngineError::Cancelled));

    let report = engine.doctor(&cfg).expect("doctor");
    assert!(report.ok);

    let diffs = engine
        .manifest_diff(&cfg, &Version::new(1, 1, 0), None)
        .expect("manifest_diff");
    assert_eq!(diffs.len(), 1);
    assert!(diffs[0].unified.contains("+version = \"1.1.0\""));
    assert!(
        fs::read_to_string(cfg.root_dir.join("Cargo.toml"))
            .expect("read")
            .contains("1.0.0")
    );

    let events = sink.events();
    assert!(events.len() >= 5);
    assert!(events.windows(2).all(|w| w[0].seq < w[1].seq));
    assert_eq!(events[0].ts, "2023-11-14T22:13:20Z");
    let _ = Duration::from_secs(0);
}
