//! Snapshot and structural contract tests for `cutver plugin schema` (Issue #163).

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;

const FIXTURE: &str = "tests/fixtures/plugin_contract.schema.json";
const UPDATE_ENV: &str = "SCHEMA_SNAPSHOT";
const UPDATE_VALUE: &str = "update";

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)
}

fn read_fixture() -> String {
    let path = fixture_path();
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| {
            panic!(
                "missing schema snapshot {} ({err}); generate it with `{UPDATE_ENV}={UPDATE_VALUE} cargo test --test plugin_schema_contract`",
                path.display()
            )
        })
        .replace("\r\n", "\n")
}

fn def_required(defs: &serde_json::Map<String, Value>, name: &str) -> BTreeSet<String> {
    defs.get(name)
        .unwrap_or_else(|| panic!("missing `$defs.{name}` in plugin contract schema"))
        .get("required")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|v| v.as_str().expect("required entry is string").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn def_properties<'a>(defs: &'a serde_json::Map<String, Value>, name: &str) -> &'a serde_json::Map<String, Value> {
    defs.get(name)
        .unwrap_or_else(|| panic!("missing `$defs.{name}` in plugin contract schema"))
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or_else(|| panic!("`$defs.{name}` has no properties object"))
}

#[test]
fn plugin_contract_schema_matches_committed_snapshot() {
    let generated = cutver_pdk::schema::contract_schema_json().replace("\r\n", "\n");
    if std::env::var(UPDATE_ENV).ok().as_deref() == Some(UPDATE_VALUE) {
        let path = fixture_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create fixture dir");
        }
        std::fs::write(&path, &generated).expect("write schema snapshot");
        return;
    }

    let committed = read_fixture();
    if generated != committed {
        panic!(
            "plugin contract schema drifted from {FIXTURE}.\n\
             Regenerate it after intentional DTO changes with:\n\n  \
             {UPDATE_ENV}={UPDATE_VALUE} cargo test --test plugin_schema_contract\n"
        );
    }
}

#[test]
fn plugin_contract_schema_covers_all_capabilities_and_optionality() {
    let schema: Value = cutver_pdk::schema::contract_schema();
    assert_eq!(
        schema.get("$schema").and_then(Value::as_str),
        Some("https://json-schema.org/draft/2020-12/schema")
    );

    let defs = schema
        .get("$defs")
        .and_then(Value::as_object)
        .expect("schema must contain $defs");

    for expected in [
        "PluginInvocation",
        "Capability",
        "PluginOperation",
        "ManifestReadRequest",
        "ManifestReadResponse",
        "ManifestWriteRequest",
        "ManifestWriteResponse",
        "ManifestDependencyKind",
        "ManifestDependency",
        "ManifestLockfileEntry",
        "ManifestReadDependenciesRequest",
        "ManifestReadDependenciesResponse",
        "ManifestWriteDependencyRequest",
        "ManifestWriteDependencyResponse",
        "ManifestReadLockfileRequest",
        "ManifestReadLockfileResponse",
        "PreBumpPayload",
        "PreBumpResponse",
        "PostBumpPayload",
        "PostReleasePayload",
        "PostCommitPayload",
        "PrePublishPayload",
        "PostTagPayload",
        "PostPushPayload",
        "PrePromotePayload",
        "PostPromotePayload",
        "PostNotesSyncPayload",
        "RollbackPayload",
        "PublishFailedPayload",
        "ChangelogRenderRequest",
        "PluginContributor",
        "PluginCommitEntry",
        "ChangelogRenderResponse",
        "VersioningComputeRequest",
        "VersioningComputeResponse",
        "ForgeAssetConflictMode",
        "ForgeUpsertReleaseRequest",
        "ForgeUpsertReleaseResponse",
        "ForgeSyncNotesRequest",
        "ForgeSyncNotesResponse",
        "ForgeUploadAssetRequest",
        "ForgeUploadAssetResponse",
    ] {
        assert!(defs.contains_key(expected), "schema missing `$defs.{expected}`");
    }

    let ops: BTreeSet<&str> = defs["PluginOperation"]["enum"]
        .as_array()
        .expect("PluginOperation must be an enum")
        .iter()
        .map(|v| v.as_str().expect("operation is string"))
        .collect();
    let expected_ops: BTreeSet<&str> = [
        "read",
        "write",
        "read_dependencies",
        "write_dependency_requirement",
        "read_lockfile",
        "on_pre_bump",
        "on_post_bump",
        "on_post_commit",
        "on_pre_publish",
        "on_post_tag",
        "on_post_push",
        "on_post_release",
        "on_pre_promote",
        "on_post_promote",
        "on_post_notes_sync",
        "on_rollback",
        "on_publish_failed",
        "render",
        "compute",
        "upsert_release",
        "sync_notes",
        "upload_asset",
    ]
    .into_iter()
    .collect();
    assert_eq!(ops, expected_ops);

    let inv_req = def_required(defs, "PluginInvocation");
    for field in ["protocol", "capability", "operation", "payload"] {
        assert!(inv_req.contains(field), "PluginInvocation must require `{field}`");
    }

    let manifest_req = def_required(defs, "ManifestReadRequest");
    for field in ["path", "content"] {
        assert!(
            manifest_req.contains(field),
            "ManifestReadRequest must require `{field}`"
        );
    }

    let forge_sync_req = def_required(defs, "ForgeSyncNotesRequest");
    for field in ["root_dir", "version", "tag_name", "commit_sha", "notes", "dry_run"] {
        assert!(
            forge_sync_req.contains(field),
            "ForgeSyncNotesRequest must require `{field}`"
        );
    }
    assert!(
        !forge_sync_req.contains("source"),
        "ForgeSyncNotesRequest.source must be optional"
    );

    assert!(
        !def_required(defs, "ChangelogRenderRequest").contains("previous_tag"),
        "ChangelogRenderRequest.previous_tag must be optional"
    );
    assert!(
        !def_required(defs, "PostReleasePayload").contains("notes"),
        "PostReleasePayload.notes must be optional"
    );
    assert!(
        !def_required(defs, "PreBumpResponse").contains("reason"),
        "PreBumpResponse.reason must be optional"
    );
    assert!(
        !def_required(defs, "ManifestDependency").contains("requirement"),
        "ManifestDependency.requirement must be optional"
    );
    assert!(
        !def_required(defs, "PostCommitPayload").contains("package"),
        "PostCommitPayload.package must be optional"
    );

    let commit_props = def_properties(defs, "PluginCommitEntry");
    assert!(
        commit_props.contains_key("type"),
        "PluginCommitEntry must expose wire property `type`"
    );
    assert!(
        !commit_props.contains_key("r#type"),
        "PluginCommitEntry must not expose raw Rust identifier `r#type`"
    );
}

#[cfg(feature = "plugins")]
#[test]
fn cli_plugin_schema_emits_snapshot_bytes() {
    let fixture = common::Fixture::new("plugin-schema-cli");
    let out = common::cutver_command(&fixture.dir)
        .args(["plugin", "schema"])
        .output()
        .expect("run cutver plugin schema");
    assert!(
        out.status.success(),
        "cutver plugin schema failed:\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout)
        .expect("utf8 stdout")
        .replace("\r\n", "\n");
    assert_eq!(stdout, read_fixture());
}

#[cfg(not(feature = "plugins"))]
#[test]
fn cli_plugin_schema_fails_closed_without_plugins_feature() {
    let fixture = common::Fixture::new("plugin-schema-lean");
    let out = common::cutver_command(&fixture.dir)
        .args(["plugin", "schema"])
        .output()
        .expect("run cutver plugin schema");
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("--features plugins"),
        "expected lean refusal to mention `--features plugins`, got: {stderr}"
    );
}
