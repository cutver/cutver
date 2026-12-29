//! D2 (T2, S6/#381): a plugin's `read` answer belongs to the workspace it was asked in.
//!
//! The memo that stopped `cutver doctor` asking twice was keyed by `(program, relative path,
//! content)` — the whole question `manifest.v1` carries, and exactly the defect. A
//! `runtime = "process"` plugin runs with `cwd = root_dir` (#367 S1), so the same program asked the
//! same relative path with the same bytes in two different workspaces can answer differently. A host
//! that keeps one process and opens a second workspace was served the first workspace's answer and
//! never invoked the plugin at all.
//!
//! No in-tree CLI caller can see this (one workspace, one command per process), but the published
//! `cutver-core` can, and `cutver-mcp` is the declared next step (`odd/tasks/1.0.x-stabilization.md`
//! L2). So the pin builds that host directly, through the public engine API: two managers, two roots,
//! one program, one relative path, one pair of identical bytes.
//!
//! Both platforms run this: the fixture is a batch file on Windows and a POSIX script elsewhere, so
//! no assertion hides behind `#[cfg(unix)]`.

mod common;

use common::FixtureGuard;
use cutver::manifest::{ManifestEditor, PluginManifestEditor};
use cutver::plugin::{Capability, PluginConfig, PluginManager, PluginName, RuntimeKind};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Appends one line per invocation to `calls.log` in the working directory it was started in — which
/// is the workspace root, not the host's — and answers with the version the *workspace* declares in
/// `answer.txt`, so the answer depends on the scope and on nothing the `read` request carries.
const SCRIPT_UNIX: &str = r#"#!/bin/sh
cat >/dev/null
printf 'run\n' >> calls.log
V=$(cat answer.txt)
printf '{"version":"%s"}' "$V"
"#;

/// The same plugin for Windows: `findstr` drains the envelope it was handed, which is the only way a
/// batch file keeps stdin.
const SCRIPT_WINDOWS: &str =
    "@echo off\r\nfindstr . >nul\r\necho run>>calls.log\r\nset /p V=<answer.txt\r\necho {\"version\":\"%V%\"}\r\n";

fn script_name() -> &'static str {
    if cfg!(windows) {
        "scope-probe.cmd"
    } else {
        "scope-probe.sh"
    }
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

/// The invocation records this workspace's plugin appended, one per call.
fn invocations(root: &Path) -> Vec<String> {
    let log = root.join("calls.log");
    std::fs::read_to_string(&log)
        .map(|recorded| recorded.lines().map(str::to_string).collect())
        .unwrap_or_else(|err| {
            panic!(
                "the plugin was never invoked in {} ({} was not written): {err}",
                root.display(),
                log.display()
            )
        })
}

#[test]
fn the_same_question_in_two_workspaces_gets_each_workspaces_own_answer() {
    let guard = FixtureGuard::new("plugin-answer-scope");
    let fixture = guard.fixture();

    fixture.write(script_name(), if cfg!(windows) { SCRIPT_WINDOWS } else { SCRIPT_UNIX });
    make_executable(&fixture.dir.join(script_name()));
    let program = fixture.dir.join(script_name()).to_string_lossy().replace('\\', "/");

    // One document, byte for byte the same in both workspaces: `read` cannot tell them apart, which
    // is the point — only the workspace can.
    let document = "apiVersion: v2\nname: scope-probe\nversion: 0.0.0\n";
    let maps = |root: &str, version: &str| -> PathBuf {
        fixture.write(format!("{root}/Chart.yaml"), document);
        fixture.write(format!("{root}/answer.txt"), &format!("{version}\n"));
        fixture.dir.join(root)
    };
    let first = maps("first", "1.0.0");
    let second = maps("second", "2.0.0");

    // The same declaration for both: same program, same relative path, same bytes.
    let plugin = PluginName::new("scope-probe").unwrap();
    let declarations: HashMap<PluginName, PluginConfig> = HashMap::from([(
        plugin.clone(),
        PluginConfig {
            runtime: RuntimeKind::Process,
            source: None,
            hash: None,
            command: Some(program),
            capabilities: vec![Capability::ManifestV1],
            events: vec![],
            manifest_match: vec![],
            permissions: Default::default(),
            timeout_seconds: None,
            config: None,
            ..Default::default()
        },
    )]);

    let read_in = |root: &Path| {
        let manager = Arc::new(
            PluginManager::from_config(&declarations, root)
                .expect("the declared plugin loads against this workspace root"),
        );
        let editor = PluginManifestEditor::new(plugin.clone(), "Chart.yaml".into(), manager);
        editor
            .read_version(document)
            .unwrap_or_else(|err| panic!("the plugin answers in {}: {err:?}", root.display()))
            .to_string()
    };

    assert_eq!(
        read_in(&first),
        "1.0.0",
        "the first workspace is served the version its own plugin answered"
    );
    assert_eq!(
        invocations(&first).len(),
        1,
        "and it was really invoked: one document, one read, one child"
    );

    assert_eq!(
        read_in(&second),
        "2.0.0",
        "the second workspace has the same program, the same relative path and the same bytes, and a \
         different answer: its scope is part of the question, so it is a different question"
    );
    assert_eq!(
        invocations(&second).len(),
        1,
        "and the second workspace's plugin was invoked exactly once for it, not served the first \
         workspace's answer"
    );
}
