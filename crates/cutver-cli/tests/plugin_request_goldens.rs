//! Golden request bytes for every request shape that crosses the process-plugin
//! boundary.
//!
//! A `runtime = "process"` plugin reads its request off stdin and parses it with
//! whatever JSON library its language ships. That makes the *bytes* the contract:
//! an appended newline that a lenient parser tolerates in one language, a length
//! prefix, or a field that stops being omitted because someone dropped a
//! `skip_serializing_if` are all invisible until a plugin written in Python
//! breaks (#369 S5). Nothing in this suite asserted the bytes before this file:
//! every fixture that reads the request uses `cat` or `read -r line`, and both
//! are framing-agnostic.
//!
//! ## What this pins, and what it does not
//!
//! - **Pinned here, byte for byte**: the envelope's field order, the capability
//!   and operation wire strings, the omission of absent `Option` fields against
//!   their presence as `false`/`[]`, the sorted key order inside `payload`, and
//!   the framing (no line ending, no length prefix, nothing before `{`). The bytes
//!   are produced by `encode_invocation`, the same function the driver calls, so
//!   framing added **inside that function** fails here. Framing added at its call
//!   site — between `encode_invocation` and `proc::run_capture`, or inside the
//!   supervisor's write — does not, and that is the gap only a real child closes.
//! - **Pinned here, by digest**: the sha256 of each request, so the `cutver/plugins`
//!   repository can reconcile its decoder with one `sha256sum` instead of a byte
//!   diff. It runs only under `--features plugins`, because the digest half has
//!   nothing to pin without the wire format that feature compiles; the byte
//!   assertions above run everywhere. `sha2` is a dev-dependency of this package
//!   since the engine moved (ADR-0007), so the digest costs no shipped dependency.
//! - **Not pinned here**: the byte count a child actually receives — the fixture
//!   suite that spawns a plugin and parses a real request covers that half — and
//!   the *values* production computes (a real commit list, a real `CHANGELOG.md`),
//!   which belong to the tests of each capability. What this file owns is the shape
//!   and the framing of one request per shape.
//!
//! ## Why `changelog.v1` has two files
//!
//! `tests/fixtures/plugin_wire_contract/changelog_request.json` is committed
//! byte-identical to `plugins/github-releases/tests/fixtures/changelog_request.json`,
//! and that twin pins one *full* instance (every optional present). The golden
//! here is the same shape with every optional absent, which is the half of the
//! contract the twin cannot show. Neither is redundant and neither moves.
//!
//! ## Reconciling a failure
//!
//! A failing test writes the bytes it produced to the OS temp directory and names
//! that path in the panic, together with the digest. If the change is intended,
//! the fix is to copy that file over the fixture *and* update the digest, in both
//! repositories when the shape is shared.

use std::path::{Path, PathBuf};

use cutver::plugin::driver::process::encode_invocation;
use cutver::plugin::dto::{
    ChangelogRenderRequest, CheckInspectRequest, CheckPhase, ForgeAssetConflictMode, ForgeSyncNotesRequest,
    ForgeUploadAssetRequest, ForgeUpsertReleaseRequest, ManifestDependencyKind, ManifestReadDependenciesRequest,
    ManifestReadLockfileRequest, ManifestReadRequest, ManifestWriteDependencyRequest, ManifestWriteRequest,
    PluginCommitEntry, PluginInvocation, PostBumpPayload, PostCommitPayload, PostNotesSyncPayload, PostPromotePayload,
    PostPushPayload, PostReleasePayload, PostTagPayload, PreBumpPayload, PrePromotePayload, PrePublishPayload,
    PublishFailedPayload, PublishPluginRequest, RollbackPayload, VersioningComputeRequest,
};
use cutver::plugin::types::{PluginCall, PluginName};

/// One committed request, and the call that produced it.
struct Golden {
    /// Repository-relative path of the committed bytes.
    fixture: &'static str,
    /// The dispatch call, which fixes the capability and the operation on the wire.
    call: PluginCall,
    /// Builds the typed request exactly as production does, then wraps it.
    request: fn(PluginCall) -> PluginInvocation,
    /// `sha256` of the bytes on the wire, lowercase hex.
    sha256: &'static str,
}

/// Every request shape the host can put on a plugin's stdin.
///
/// `manifest.v1` and `lifecycle.v1` each carry more than one request, so this is
/// one entry per *shape*, not one per capability name: a shape nobody pins is a
/// shape a non-Rust author discovers by hand.
fn goldens() -> Vec<Golden> {
    vec![
        Golden {
            fixture: "tests/fixtures/plugin_requests/changelog-render.json",
            call: PluginCall::ChangelogRender,
            request: changelog_render,
            sha256: "49275903e7fdf29c074b33be885e327fae71e0e959ab978783b3b5ff1b5203e7",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/manifest-read.json",
            call: PluginCall::ManifestRead,
            request: manifest_read,
            sha256: "3e20e0889ea8ac8dfbf5f22dfdf1e7cff47908a305e2af979402c10f17638077",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/manifest-write.json",
            call: PluginCall::ManifestWrite,
            request: manifest_write,
            sha256: "62481dd6e86b7e1348cfce7c201a8efc30e9cbcc419ac3c39f8e8f623a5c1cff",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/manifest-read-dependencies.json",
            call: PluginCall::ManifestReadDependencies,
            request: manifest_read_dependencies,
            sha256: "a0002a12b0c782245531068996131b69c0ddb689ef2ce0d547c38ad6641de5f4",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/manifest-write-dependency-requirement.json",
            call: PluginCall::ManifestWriteDependencyRequirement,
            request: manifest_write_dependency_requirement,
            sha256: "84f7def34c0c9ea726b60b144d23471a8b6ebd4655bea246880a43fb3ec6d8c3",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/manifest-read-lockfile.json",
            call: PluginCall::ManifestReadLockfile,
            request: manifest_read_lockfile,
            sha256: "908c5193ec885d0f87207a521b5afcce26e2d33dc01d564248bddc17a903035a",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/versioning-compute.json",
            call: PluginCall::VersioningCompute,
            request: versioning_compute,
            sha256: "10d7425cfc5ff6fb5196765268f13b3cfa3f964d0ca61910e4547509c34458d2",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-pre-bump.json",
            call: PluginCall::PreBump,
            request: pre_bump,
            sha256: "a5b3750f1d4ee98b15c49d6408893d10a7b8558c65c94f299ac145ebf4fa657a",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-bump.json",
            call: PluginCall::PostBump,
            request: post_bump,
            sha256: "edfcc151530a14f6b2e8092bdebab0124cf73763a86abbc82274211c86134713",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-release.json",
            call: PluginCall::PostRelease,
            request: post_release,
            sha256: "9746f6533375aa22ad5dfbb3550dab267e555e98d2d9ae6077f2a97bf56603d6",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/forge-upsert-release.json",
            call: PluginCall::ForgeUpsertRelease,
            request: forge_upsert_release,
            sha256: "5ea4955972e6b8226f60c9e2bc11a398ef3bb40ca794d2d7644aeab567bfb27d",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/forge-sync-notes.json",
            call: PluginCall::ForgeSyncNotes,
            request: forge_sync_notes,
            sha256: "87b11a7eccaabac412783b8bd1dbed0f7350dd91f04589e5029307ece6ecf11d",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/forge-upload-asset.json",
            call: PluginCall::ForgeUploadAsset,
            request: forge_upload_asset,
            sha256: "b8bd20ede8bc748bc390a7769d056ddd4ec00f17d4f0ccff613bc49eed353726",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-commit.json",
            call: PluginCall::PostCommit,
            request: post_commit,
            sha256: "0ae12fef5bacc7d480d0e0492466021432440b57d600b04afc0371cb4e45c44a",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-pre-publish.json",
            call: PluginCall::PrePublish,
            request: pre_publish,
            sha256: "d6d4e6718b1c0c803d7a092b01bc0a2def9cf80e581d0524aa66e9f39f38ce62",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-tag.json",
            call: PluginCall::PostTag,
            request: post_tag,
            sha256: "c42e0095f50f59de42939341b8be1eb583e9cb337b6e6ffda4de33192e690ad0",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-push.json",
            call: PluginCall::PostPush,
            request: post_push,
            sha256: "30649c9ad9de8d8381df6dd74dc659b7464b62f2ef95d46aa3afc096e965d77f",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-pre-promote.json",
            call: PluginCall::PrePromote,
            request: pre_promote,
            sha256: "ff816ca424f52813d1e85b9e4d3c1d162a6585f4befd3b2a2da34758607f4a63",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-promote.json",
            call: PluginCall::PostPromote,
            request: post_promote,
            sha256: "36b7a05dd0e72d5172a182cd9722910695f446176bf3181f54c14308bd06d4cc",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-post-notes-sync.json",
            call: PluginCall::PostNotesSync,
            request: post_notes_sync,
            sha256: "13308296fda4be56798ee7674ce06cdb9c1b6585f99a26a54dd71410a79ad9d3",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-rollback.json",
            call: PluginCall::Rollback,
            request: rollback,
            sha256: "b29032a2f48c4543bd1d1202c61457ebae108e8671c73e2d2f9a4e9a0344d4bf",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/lifecycle-publish-failed.json",
            call: PluginCall::PublishFailed,
            request: publish_failed,
            sha256: "719b77aff73b73d273aae5dd6e5e4baf844a77b1a83eb875ba8a8db1d59568a0",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/check-inspect.json",
            call: PluginCall::CheckInspect,
            request: check_inspect,
            sha256: "c0b26c7ff9d166d0bd82ad538d888220af7db83676fed2d82b5f648c7a70edac",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/publish-verify.json",
            call: PluginCall::PublishVerify,
            request: publish_verify,
            sha256: "b6f0cd76a2731567372b5b6316dfb12887f0ba179f1ec4f53bfa4be5c98c8e64",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/publish-dry-run.json",
            call: PluginCall::PublishDryRun,
            request: publish_dry_run,
            sha256: "f1ba4028dd36a308463ce22da86454e1ec46e123b2a18d4886d2059db6798538",
        },
        Golden {
            fixture: "tests/fixtures/plugin_requests/publish-execute.json",
            call: PluginCall::PublishExecute,
            request: publish_execute,
            sha256: "0567a7ab70c3bf210a175e2a6eb8b7152c89f55ebe8940c7667c7c82db621b81",
        },
    ]
}

/// `changelog.v1` with **every optional absent**: `previous_tag`, `repository`
/// and `compare_url` are omitted rather than sent as `null`, and the two
/// `#[serde(default)]` collections are present as `[]` because a plugin may read
/// them unconditionally (`docs/guides/plugin-overview.md`).
///
/// The values obey the invariants production keeps, because a golden that says
/// `"is_prerelease": true` beside `"version": "1.2.0"` teaches the wrong thing
/// even though it pins the shape: the host derives the flag from the version
/// (`crates/cutver-core/src/changelog/context/assemble.rs`), and it sends the full 40-character sha
/// (`crates/cutver-core/src/git/log/range.rs`), not a short one.
fn changelog_render(call: PluginCall) -> PluginInvocation {
    let request = ChangelogRenderRequest {
        root_dir: "/workspace".to_string(),
        version: "1.3.0-rc.1".to_string(),
        tag_name: "v1.3.0-rc.1".to_string(),
        previous_tag: None,
        release_date: "2026-03-14".to_string(),
        commits: vec![PluginCommitEntry {
            sha: "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0".to_string(),
            message: "feat: add tree view".to_string(),
            r#type: Some("feat".to_string()),
            scope: None,
            author_name: None,
            pr_number: None,
            is_breaking: false,
        }],
        repository: None,
        compare_url: None,
        is_prerelease: true,
        contributors: vec![],
    };
    PluginInvocation::new(call, &request).expect("the changelog request serializes")
}

fn manifest_read(call: PluginCall) -> PluginInvocation {
    let request = ManifestReadRequest {
        path: "Chart.yaml".to_string(),
        content: "apiVersion: v2\nname: chart\nversion: 1.2.3\n".to_string(),
    };
    PluginInvocation::new(call, &request).expect("the manifest read request serializes")
}

fn manifest_write(call: PluginCall) -> PluginInvocation {
    let request = ManifestWriteRequest {
        path: "Chart.yaml".to_string(),
        content: "apiVersion: v2\nname: chart\nversion: 1.2.4\n".to_string(),
        current_version: "1.2.3".to_string(),
        next_version: "1.2.4".to_string(),
    };
    PluginInvocation::new(call, &request).expect("the manifest write request serializes")
}

fn manifest_read_dependencies(call: PluginCall) -> PluginInvocation {
    let request = ManifestReadDependenciesRequest {
        path: "packages/app/package.json".to_string(),
        content: "{\"name\":\"app\",\"version\":\"1.0.0\"}\n".to_string(),
    };
    PluginInvocation::new(call, &request).expect("the manifest read_dependencies request serializes")
}

fn manifest_write_dependency_requirement(call: PluginCall) -> PluginInvocation {
    let request = ManifestWriteDependencyRequest {
        path: "packages/app/package.json".to_string(),
        content: "{\"dependencies\":{\"core\":\"^1.0.0\"}}\n".to_string(),
        dependency: "core".to_string(),
        kind: ManifestDependencyKind::Normal,
        current_requirement: "^1.0.0".to_string(),
        next_requirement: "^1.1.0".to_string(),
    };
    PluginInvocation::new(call, &request).expect("the manifest write_dependency_requirement request serializes")
}

fn manifest_read_lockfile(call: PluginCall) -> PluginInvocation {
    let request = ManifestReadLockfileRequest {
        path: "custom.lock".to_string(),
        content: "[]\n".to_string(),
    };
    PluginInvocation::new(call, &request).expect("the manifest read_lockfile request serializes")
}

/// `versioning.v1` on a first release, so `previous_tag` is absent.
fn versioning_compute(call: PluginCall) -> PluginInvocation {
    let request = VersioningComputeRequest {
        root_dir: "/workspace".to_string(),
        current_version: "0.0.0".to_string(),
        bump_level: "minor".to_string(),
        tag_prefix: "v".to_string(),
        previous_tag: None,
        commits: vec![
            "feat: add tree view".to_string(),
            "fix!: correct tag prefix".to_string(),
        ],
    };
    PluginInvocation::new(call, &request).expect("the versioning request serializes")
}

fn pre_bump(call: PluginCall) -> PluginInvocation {
    let request = PreBumpPayload {
        root_dir: "/workspace".to_string(),
        current_version: "1.2.3".to_string(),
        next_version: "1.3.0".to_string(),
        bump_level: "minor".to_string(),
        tag_name: "v1.3.0".to_string(),
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("the pre-bump payload serializes")
}

fn post_bump(call: PluginCall) -> PluginInvocation {
    let request = PostBumpPayload {
        root_dir: "/workspace".to_string(),
        current_version: "1.2.3".to_string(),
        next_version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        modified_files: vec!["Cargo.toml".to_string(), "CHANGELOG.md".to_string()],
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("the post-bump payload serializes")
}

/// `post_release` with no notes, so `notes` is absent rather than `null`.
fn post_release(call: PluginCall) -> PluginInvocation {
    let request = PostReleasePayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        dry_run: false,
        notes: None,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("the post-release payload serializes")
}

fn forge_upsert_release(call: PluginCall) -> PluginInvocation {
    let request = ForgeUpsertReleaseRequest {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        title: None,
        notes: None,
        draft: None,
        prerelease: false,
        dry_run: true,
    };
    PluginInvocation::new(call, &request).expect("the forge upsert_release payload serializes")
}

fn forge_sync_notes(call: PluginCall) -> PluginInvocation {
    let request = ForgeSyncNotesRequest {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        notes: "## 1.3.0\n\n- Added forge sync.".to_string(),
        dry_run: false,
        source: None,
    };
    PluginInvocation::new(call, &request).expect("the forge sync_notes payload serializes")
}

fn forge_upload_asset(call: PluginCall) -> PluginInvocation {
    let request = ForgeUploadAssetRequest {
        root_dir: "/workspace".to_string(),
        tag_name: "v1.3.0".to_string(),
        path: "dist/app.tar.gz".to_string(),
        name: "app.tar.gz".to_string(),
        sha256: "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2".to_string(),
        mode: ForgeAssetConflictMode::Replace,
        dry_run: false,
    };
    PluginInvocation::new(call, &request).expect("the forge upload_asset payload serializes")
}

fn post_commit(call: PluginCall) -> PluginInvocation {
    let request = PostCommitPayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("post_commit serializes")
}

fn pre_publish(call: PluginCall) -> PluginInvocation {
    let request = PrePublishPayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("pre_publish serializes")
}

fn post_tag(call: PluginCall) -> PluginInvocation {
    let request = PostTagPayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("post_tag serializes")
}

fn post_push(call: PluginCall) -> PluginInvocation {
    let request = PostPushPayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        pushed_refs: vec!["refs/tags/v1.3.0".to_string()],
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("post_push serializes")
}

fn pre_promote(call: PluginCall) -> PluginInvocation {
    let request = PrePromotePayload {
        root_dir: "/workspace".to_string(),
        current_version: "1.3.0-rc.1".to_string(),
        next_version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        channel: "stable".to_string(),
        dry_run: false,
        package: None,
    };
    PluginInvocation::new(call, &request).expect("pre_promote serializes")
}

fn post_promote(call: PluginCall) -> PluginInvocation {
    let request = PostPromotePayload {
        root_dir: "/workspace".to_string(),
        current_version: "1.3.0-rc.1".to_string(),
        next_version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        channel: "stable".to_string(),
        dry_run: false,
        package: None,
    };
    PluginInvocation::new(call, &request).expect("post_promote serializes")
}

fn post_notes_sync(call: PluginCall) -> PluginInvocation {
    let request = PostNotesSyncPayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        source: ".github/releases/v1.3.0.md".to_string(),
        plugin: "github-publish".to_string(),
        changed: true,
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("post_notes_sync serializes")
}

fn rollback(call: PluginCall) -> PluginInvocation {
    let request = RollbackPayload {
        root_dir: "/workspace".to_string(),
        current_version: "1.2.3".to_string(),
        next_version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        error: "post_bump failed".to_string(),
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("rollback serializes")
}

fn publish_failed(call: PluginCall) -> PluginInvocation {
    let request = PublishFailedPayload {
        root_dir: "/workspace".to_string(),
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        step: "publish_commands".to_string(),
        error: "exit status 1".to_string(),
        resume_command:
            "cutver release publish --tag v1.3.0 --commit 4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4 --resume".to_string(),
        dry_run: false,
        package: None,
        channel: None,
    };
    PluginInvocation::new(call, &request).expect("publish_failed serializes")
}

fn check_inspect(call: PluginCall) -> PluginInvocation {
    let request = CheckInspectRequest {
        root_dir: "/workspace".to_string(),
        version: "1.2.3".to_string(),
        tag_name: "v1.2.3".to_string(),
        channel: "stable".to_string(),
        phase: CheckPhase::Doctor,
        dry_run: true,
        files: vec!["Cargo.toml".to_string()],
    };
    PluginInvocation::new(call, &request).expect("check_inspect serializes")
}

fn publish_verify(call: PluginCall) -> PluginInvocation {
    publish_plugin_request(call, true)
}

fn publish_dry_run(call: PluginCall) -> PluginInvocation {
    publish_plugin_request(call, true)
}

fn publish_execute(call: PluginCall) -> PluginInvocation {
    publish_plugin_request(call, false)
}

fn publish_plugin_request(call: PluginCall, dry_run: bool) -> PluginInvocation {
    let request = PublishPluginRequest {
        root_dir: "/workspace".to_string(),
        package: None,
        version: "1.3.0".to_string(),
        tag_name: "v1.3.0".to_string(),
        commit_sha: "4f2c1ab8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4".to_string(),
        dry_run,
        artifact_path: None,
    };
    PluginInvocation::new(call, &request).expect("publish_plugin_request serializes")
}

/// The bytes the host hands to the child, produced through the driver's own encoder.
///
/// Going through [`encode_invocation`] rather than calling `serde_json` here is the point: the
/// framing has one author, so appending a newline in the driver fails these tests. What this still
/// does not cover is the call site that passes the result to the supervisor, and the byte count a
/// child actually receives; the fixture suite that parses real requests covers that half.
fn wire_bytes(golden: &Golden) -> Vec<u8> {
    let name = PluginName::new("golden-probe").expect("'golden-probe' is a valid plugin name");
    encode_invocation(&name, &(golden.request)(golden.call)).expect("a golden request serializes to bytes")
}

fn fixture_path(golden: &Golden) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(golden.fixture)
}

/// Describes one mismatch, preserving the produced bytes somewhere the author can copy from.
///
/// Every mismatch of a run is collected and reported together: fixing one fixture at a time and
/// re-running to discover the next is the kind of friction that teaches an author to stop running
/// the test.
fn describe_mismatch(golden: &Golden, produced: &[u8], reason: &str) -> String {
    let name = golden.fixture.rsplit('/').next().unwrap_or(golden.fixture);
    let saved = std::env::temp_dir().join(format!("cutver-golden-{name}"));
    let saved_note = match std::fs::write(&saved, produced) {
        Ok(()) => format!("the bytes produced now were written to {}", saved.display()),
        Err(error) => format!("the bytes could not be written to {}: {error}", saved.display()),
    };

    #[cfg(feature = "plugins")]
    let digest = format!("sha256 {}", sha256_hex(produced));
    #[cfg(not(feature = "plugins"))]
    let digest = "sha256 unavailable (run with --features plugins)".to_string();

    format!(
        "{reason}\n  fixture: {}\n  wire:    {}\n  {digest}\n  {saved_note}\n  \
         If the change is intended, copy that file over the fixture and update the digest — in both \
         repositories when the shape is shared.",
        golden.fixture,
        String::from_utf8_lossy(produced),
    )
}

#[test]
fn every_request_shape_the_host_can_write_has_a_golden() {
    // No wildcard arm, on purpose: adding a `PluginCall` variant breaks this file's compilation, so a
    // new capability cannot reach a plugin's stdin without someone pinning its bytes here. The array
    // was written by hand before an independent verification pointed out the obvious — a hand-written
    // list cannot notice a variant it never mentioned.
    fn index(call: PluginCall) -> usize {
        match call {
            PluginCall::ManifestRead => 0,
            PluginCall::ManifestWrite => 1,
            PluginCall::PreBump => 2,
            PluginCall::PostBump => 3,
            PluginCall::PostRelease => 4,
            PluginCall::ChangelogRender => 5,
            PluginCall::VersioningCompute => 6,
            PluginCall::ManifestReadDependencies => 7,
            PluginCall::ManifestWriteDependencyRequirement => 8,
            PluginCall::ManifestReadLockfile => 9,
            PluginCall::ForgeUpsertRelease => 10,
            PluginCall::ForgeSyncNotes => 11,
            PluginCall::ForgeUploadAsset => 12,
            PluginCall::PostCommit => 13,
            PluginCall::PrePublish => 14,
            PluginCall::PostTag => 15,
            PluginCall::PostPush => 16,
            PluginCall::PrePromote => 17,
            PluginCall::PostPromote => 18,
            PluginCall::PostNotesSync => 19,
            PluginCall::Rollback => 20,
            PluginCall::PublishFailed => 21,
            PluginCall::CheckInspect => 22,
            PluginCall::PublishVerify => 23,
            PluginCall::PublishDryRun => 24,
            PluginCall::PublishExecute => 25,
        }
    }

    let mut pinned = [false; 26];
    for golden in goldens() {
        pinned[index(golden.call)] = true;
    }
    assert!(
        pinned.iter().all(|seen| *seen),
        "a PluginCall variant puts a request on a plugin's stdin and no golden pins its bytes: {pinned:?}"
    );

    // The digest is read on every feature set, not only where `sha2` is in the build: a truncated or
    // mistyped digest is a broken reconciliation for the plugins repository, not a detail of this run.
    for golden in &goldens() {
        assert_eq!(
            golden.sha256.len(),
            64,
            "{} must record a full sha256, not a placeholder",
            golden.fixture
        );
        assert!(
            golden
                .sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "{} records a digest that is not lowercase hex: {}",
            golden.fixture,
            golden.sha256
        );
    }
}

#[test]
fn every_golden_matches_the_bytes_the_host_writes() {
    let mut failures = Vec::new();
    for golden in goldens() {
        let produced = wire_bytes(&golden);
        let path = fixture_path(&golden);
        match std::fs::read(&path) {
            Ok(committed) if committed == produced => {}
            Ok(_) => failures.push(describe_mismatch(
                &golden,
                &produced,
                "the host writes bytes that differ from the committed golden",
            )),
            Err(error) => failures.push(describe_mismatch(
                &golden,
                &produced,
                &format!("the golden {} cannot be read: {error}", path.display()),
            )),
        }
    }

    assert!(failures.is_empty(), "\n\n{}", failures.join("\n\n"));
}

#[test]
fn the_wire_carries_no_framing_of_its_own() {
    // A plugin reads to the end of stdin and parses what it got. Anything the host adds around the
    // document — a trailing newline, a byte count in front of it — is a rule the author has to learn
    // the hard way, so it is pinned here instead.
    for golden in goldens() {
        let produced = wire_bytes(&golden);

        assert_eq!(
            produced.first(),
            Some(&b'{'),
            "{} must start with the document itself, never a length prefix or whitespace",
            golden.fixture
        );
        assert_eq!(
            produced.last(),
            Some(&b'}'),
            "{} must end with the document itself, never a trailing newline",
            golden.fixture
        );
        assert!(
            !produced.contains(&b'\n') && !produced.contains(&b'\r'),
            "{} contains a line ending; the request is one document with no line endings at all",
            golden.fixture
        );

        let decoded: PluginInvocation = serde_json::from_slice(&produced)
            .unwrap_or_else(|error| panic!("{} does not decode back: {error}", golden.fixture));
        assert_eq!(
            decoded,
            (golden.request)(golden.call),
            "{} decodes into a different envelope than the one that was sent",
            golden.fixture
        );
    }
}

#[cfg(feature = "plugins")]
#[test]
fn every_golden_carries_the_digest_both_repositories_reconcile_by() {
    let mut failures = Vec::new();
    for golden in goldens() {
        let produced = wire_bytes(&golden);
        if sha256_hex(&produced) != golden.sha256 {
            failures.push(describe_mismatch(
                &golden,
                &produced,
                "the host writes bytes whose sha256 is not the one this file records",
            ));
        }
    }

    assert!(failures.is_empty(), "\n\n{}", failures.join("\n\n"));
}

/// Lowercase hex `sha256`, without pulling a hex crate for one call site.
#[cfg(feature = "plugins")]
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}
