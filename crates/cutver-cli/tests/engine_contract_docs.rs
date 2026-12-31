//! Integration tests verifying #498 and ADR-0023: `cutver-core` owns canonical machine-contract
//! JSON documents (`ReleaseDocument`, `PublishDocument`, `DoctorReport`, `FailureCode`) and the
//! synchronous `EventSink` + `CancellationToken` contract directly, without the CLI layer.

use std::path::PathBuf;

use cutver_core::bump::{PublishSummary, Summary, Touched};
use cutver_core::contract::{
    CancellationToken, DoctorReport, EngineEvent, EventEnvelope, EventSink, EventTier, FailureCode, RunId, RunPhase,
    VecEventSink, render_failure, render_publish_json, render_report_json, render_summary_json,
};
use cutver_core::semver_bump::Bump;
use semver::Version;
use serde_json::Value;

#[test]
fn engine_renders_release_publish_doctor_and_failure_envelopes() {
    let summary = Summary {
        source: "Cargo.toml".to_string(),
        current: Version::new(1, 0, 0),
        next: Version::new(1, 1, 0),
        dry_run: false,
        preflight: vec![],
        touched: vec![Touched {
            path: "/repo/crates/app/Cargo.toml".to_string(),
            old: "1.0.0".to_string(),
            new: "1.1.0".to_string(),
        }],
        changelog: Some("/repo/CHANGELOG.md".to_string()),
        commit_message: "chore(release): v1.1.0".to_string(),
        commit: "abc1234".to_string(),
        tag: "v1.1.0".to_string(),
        tag_skipped: false,
        floating_tag: Some("v1".to_string()),
        pre_bump: None,
        post_bump: None,
        warnings: vec![],
        publish_push: true,
        publish_push_command: Some("git push origin main".to_string()),
        publish_commands: vec!["cargo publish -p app".to_string()],
        deferred: false,
        rationale: None,
        root_dir: Some(PathBuf::from("/repo")),
        notes: Some("## v1.1.0".to_string()),
    };
    let _ = Bump::Minor;
    let rel_json: Value = serde_json::from_str(&render_summary_json(&summary).expect("render summary")).unwrap();
    assert_eq!(rel_json["schemaVersion"], 1);
    assert_eq!(rel_json["released"], true);
    assert_eq!(rel_json["manifests"][0]["path"], "crates/app/Cargo.toml");
    assert_eq!(rel_json["changelog_path"], "CHANGELOG.md");

    let pub_summary = PublishSummary {
        tag: "v1.1.0".to_string(),
        commit: "abc1234".to_string(),
        push_refs: vec!["refs/tags/v1.1.0".to_string()],
        floating_tag: Some("v1".to_string()),
        publish_push_command: None,
        publish_commands: vec!["cargo publish -p app".to_string()],
        publish_command_results: vec![],
        resume_from: None,
        commands_ran: 0,
        post_release_left_alone: vec![],
        post_release_dispatched: vec!["github-publish".to_string()],
        tag_skipped: false,
        dry_run: false,
        publish_receipts: vec![],
    };
    let pub_json: Value = serde_json::from_str(&render_publish_json(&pub_summary).expect("render publish")).unwrap();
    assert_eq!(pub_json["schemaVersion"], 1);
    assert_eq!(pub_json["floating_tag_moved"], true);
    assert_eq!(pub_json["publish_commands"], serde_json::json!([]));

    let report = DoctorReport::new(vec![], None, None);
    let doc_json: Value = serde_json::from_str(&render_report_json(&report).expect("render doctor")).unwrap();
    assert_eq!(doc_json["schemaVersion"], 1);
    assert_eq!(doc_json["ok"], true);

    let fail_json: Value = serde_json::from_str(&render_failure(FailureCode::Config, "bad config").unwrap()).unwrap();
    assert_eq!(fail_json["schemaVersion"], 1);
    assert_eq!(fail_json["error"]["code"], "config");
    assert_eq!(fail_json["error"]["exitCode"], 1);
}

#[test]
fn event_sink_and_run_id_enforce_contract_and_cancellation() {
    assert!(RunId::parse("").is_err());
    assert!(RunId::parse("bad id").is_err());
    let run_id = RunId::parse("run-42").expect("valid RunId");

    let sink = VecEventSink::new();
    let started = EventEnvelope::new(
        run_id.clone(),
        1,
        "2026-12-31T00:00:00Z",
        "cutver/cutver",
        RunPhase::LoadConfig,
        EngineEvent::RunStarted {
            operation: "release.plan".to_string(),
        },
    );
    let output = EventEnvelope::new(
        run_id,
        2,
        "2026-12-31T00:00:01Z",
        "cutver/cutver",
        RunPhase::Hooks,
        EngineEvent::ProcessOutput {
            stream: "stdout".to_string(),
            line: "ok".to_string(),
        },
    );
    sink.emit(started);
    sink.emit(output);

    let recorded = sink.events();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0].tier, EventTier::Lifecycle);
    assert_eq!(recorded[0].seq, 1);
    assert_eq!(recorded[1].tier, EventTier::Stream);
    assert_eq!(recorded[1].seq, 2);

    let decoded: RunId = serde_json::from_str(&serde_json::to_string(&recorded[0].run_id).unwrap()).unwrap();
    assert_eq!(decoded.as_ref(), "run-42");

    let token = CancellationToken::new();
    assert!(!token.is_cancelled());
    token.cancel();
    assert!(token.is_cancelled());
}
