//! S6 (#381), the bound: a read-only command invokes its plugin once per document, at any size.
//!
//! `cutver doctor` reads every manifest once to check for drift and then reads the one document it
//! reports on again for the dashboard row. Those are one question about one document, and the memo
//! that made them one invocation had a 64-entry bound it enforced by **clearing itself**, so a
//! workspace with 65 plugin-backed manifests was back to two invocations for the reported document —
//! the defect #381 fixed, returned exactly where it must not (`cutver doctor`: 64 manifests → 64
//! invocations, 65 → 66, 130 → 131 before this pin was written).
//!
//! The count is the invariant: one invocation per document per run, whatever the workspace size, and
//! never more than one per document. The fixture records the `path` each invocation was asked for, so
//! a failure names the documents instead of a bare number, and the run is serialized
//! (`RAYON_NUM_THREADS=1`) because the fixture plugin appends to one log and concurrent appends from a
//! batch file can lose a line — the schedule is not what this pins.
//!
//! Nothing caches an answer here: the redundant read was deleted, not memoized, so the property is
//! "the run never asks the same document twice" — which holds at any size and cannot be lost by an
//! eviction policy. The 130-manifest case is kept as the counter-reproduction the defect was measured
//! on (130 manifests appended 131 records).

mod common;

use common::{FixtureGuard, cutver_command};
use std::path::Path;

/// One more manifest than the read-memo this replaces used to hold, which is where its clear happened.
const MANIFESTS: usize = 65;

/// The workspace size the defect was measured at: 130 manifests appended 131 invocation records.
const MANY_MANIFESTS: usize = 130;

/// The version every fixture manifest carries, so `doctor` reports on a clean workspace: drift would
/// change what it reports, and this pin is about how many times it asks.
const VERSION: &str = "1.2.3";

/// The recording fixture: one `run` line per invocation and the envelope it answered, both in the
/// workspace root the child runs in.
const RECORDING_UNIX: &str = r#"#!/bin/sh
INPUT=$(cat)
printf 'run\n' >> calls.log
printf '%s\n' "$INPUT" >> requests.log
printf '{"version": "1.2.3"}'
"#;

/// The same fixture for Windows: `findstr` both drains the envelope it was handed and appends it,
/// which is the only way a batch file keeps stdin.
const RECORDING_WINDOWS: &str =
    "@echo off\r\nfindstr . >>requests.log\r\necho run>>calls.log\r\necho {\"version\": \"1.2.3\"}\r\n";

fn script_name() -> &'static str {
    if cfg!(windows) { "probe.cmd" } else { "probe.sh" }
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)
            .expect("the fixture script exists")
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms).expect("the fixture script is executable");
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// The workspace path of manifest `index`, zero-padded so the config and the files agree.
fn manifest_path(index: usize) -> String {
    format!("m{index:03}/Chart.yaml")
}

/// A workspace of `manifests` `kind = "plugin"` manifests, every one of them answered by the same
/// `runtime = "process"` child.
fn workspace(name: &str, manifests: usize) -> FixtureGuard {
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();

    fixture.write(
        script_name(),
        if cfg!(windows) {
            RECORDING_WINDOWS
        } else {
            RECORDING_UNIX
        },
    );
    make_executable(&fixture.dir.join(script_name()));
    let command = fixture.dir.join(script_name()).to_string_lossy().replace('\\', "/");

    let mut config = format!("[version]\ncurrent_source = \"{}\"\n", manifest_path(0));
    for index in 0..manifests {
        let path = manifest_path(index);
        fixture.write(&path, &format!("apiVersion: v2\nname: probe\nversion: {VERSION}\n"));
        config.push_str(&format!(
            "\n[[manifest]]\npath = \"{path}\"\nkind = \"plugin\"\nplugin = \"probe\"\n"
        ));
    }
    config.push_str(&format!(
        "\n[plugins.probe]\nruntime = \"process\"\ncommand = \"{command}\"\ncapabilities = [\"manifest.v1\"]\nmanifest_match = [\"*/Chart.yaml\"]\n\n[plugins.probe.permissions]\nenv = [\"PATH\"]\n"
    ));
    fixture.write("cutver.toml", &config);
    guard
}

/// The invocation records the fixture plugin appended, one per child it answered for.
fn records(guard: &FixtureGuard, name: &str) -> Vec<String> {
    let log = guard.fixture().dir.join(name);
    std::fs::read_to_string(&log)
        .unwrap_or_else(|err| panic!("the fixture plugin wrote no {name} ({}): {err}", log.display()))
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

/// The `path` a recorded envelope carried, so a failure names the documents instead of a wall of JSON.
fn path_of(request: &str) -> String {
    request
        .split("\"path\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or("<no path>")
        .to_string()
}

/// D1 (T2), the property that survives without a memo: a `cutver doctor` run never asks the same
/// document twice, whatever the count.
///
/// 130 is the counter-reproduction: the read-memo this replaces cleared itself on its 65th insert, so
/// the dashboard row re-read the document the drift pass had already read and the run appended 131
/// records for 130 documents. A count that must hold at any size rules out an eviction policy as the
/// fix, and it rules out a cache: the run asks once because the second read no longer exists.
#[test]
fn a_doctor_run_never_asks_the_same_document_twice_however_many_manifests_there_are() {
    let guard = workspace("doctor-plugin-many", MANY_MANIFESTS);

    let mut command = cutver_command(&guard.fixture().dir);
    command.env("RAYON_NUM_THREADS", "1");
    let output = command.args(["doctor"]).output().expect("the cutver binary runs");

    assert!(
        output.status.success(),
        "a clean workspace is what this pin counts reads on: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let calls = records(&guard, "calls.log");
    let requests = records(&guard, "requests.log");
    let documents: Vec<String> = requests.iter().map(|request| path_of(request)).collect();

    assert_eq!(
        calls.len(),
        MANY_MANIFESTS,
        "one invocation per document, so {MANY_MANIFESTS} manifests cost {MANY_MANIFESTS}          invocations at any workspace size. Got {}: {:?}",
        calls.len(),
        documents
    );

    let mut distinct = documents.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        MANY_MANIFESTS,
        "no document is asked twice in one run, whatever the count: {documents:?}"
    );
}

/// S6 (#381): `cutver doctor` over a workspace of 65 plugin-backed manifests appends exactly 65
/// invocation records — one per document, no document read twice, and the dashboard row for the
/// document the drift pass already read costs nothing.
#[test]
fn a_doctor_run_over_sixty_five_manifests_invokes_the_plugin_sixty_five_times() {
    let guard = workspace("doctor-plugin-bound", MANIFESTS);

    let mut command = cutver_command(&guard.fixture().dir);
    // The fixture plugin appends to one log, so the run is serialized: concurrent batch-file appends
    // can drop a line, and a dropped line would make the count below lie about the invocations.
    command.env("RAYON_NUM_THREADS", "1");
    let output = command.args(["doctor"]).output().expect("the cutver binary runs");

    assert!(
        output.status.success(),
        "a clean workspace is what this pin counts reads on: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let calls = records(&guard, "calls.log");
    let requests = records(&guard, "requests.log");
    let documents: Vec<String> = requests.iter().map(|request| path_of(request)).collect();

    assert_eq!(
        calls.len(),
        requests.len(),
        "every counted invocation recorded the document it was asked for, or the count and the \
         documents are not about the same calls"
    );
    assert_eq!(
        calls.len(),
        MANIFESTS,
        "S6: one `runtime = \"process\"` invocation per document per `cutver doctor` run, so {MANIFESTS} \
         manifests cost {MANIFESTS} invocations. Got {}: {:?}",
        calls.len(),
        documents
    );

    let mut distinct = documents.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        MANIFESTS,
        "no document is read twice in one run: {documents:?}"
    );
}
