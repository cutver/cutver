//! S2's gate: `Cargo.lock` may not trail the manifests, and the check has to run **before** the first
//! `cargo ... --locked` command — because that command is the thing that fails, opaquely, when it does.
//!
//! The split of work is deliberate and is the same one `tests/lean_dependency_graph.rs` explains:
//!
//! - **The comparison** lives in `scripts/lock-agreement.sh`, because an outdated lock kills cargo
//!   while it resolves the graph. A gate implemented as a `#[test]` would need cargo to build it, so
//!   it would die of the very failure it exists to explain.
//! - **The proof** lives here. `odd/tasks/ecosystem-gates.md` S5 says a gate that has never been red
//!   is a claim, not a check, so every red case below is a fixture this file mutates on purpose.
//! - **The wiring** is pinned here too: the gate is only worth what the place that runs it is worth,
//!   and this repository already shipped a rule nothing executed (`permissions.env`, #300).
//!
//! Two of these tests exist because a verification pass found them missing, not because they were
//! planned: a table header carrying a trailing comment emptied the member list (the gate then passed
//! on a drifted lock), and a `members` glob reached the caller's working directory. Both are recorded
//! in the feature document's Log, and both shapes are exactly what a shape gate is for.
//!
//! Covers S1, S2 and S5 of `odd/tasks/lock-manifest-agreement-gate.md`.

use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPT: &str = "scripts/lock-agreement.sh";
const GATE: &str = "scripts/check.sh";
const CI: &str = ".github/workflows/ci.yml";
/// The one string that identifies the step in every file. The step's display name differs between
/// them on purpose — CI reads it in the Actions UI, the local gate in a terminal — so the wiring
/// assertions anchor on the invocation instead of on a label that may be reworded.
const MARKER: &str = "lock-agreement.sh";

const ROOT_MANIFEST: &str = concat!(
    "[package]\n",
    "name = \"host\"\n",
    "version = \"2.0.0\"\n",
    "\n",
    "[workspace]\n",
    "resolver = \"2\"\n",
    "members = [\n",
    "    \"engine\",\n",
    "]\n",
);

fn repo_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(relative)
}

fn repo_text(relative: &str) -> String {
    let path = repo_path(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
        .replace("\r\n", "\n")
}

/// The POSIX shell `scripts/check.sh` already requires from every contributor. Probed rather than
/// assumed, and **loud** when missing: returning quietly here would report six `ok`s for six checks
/// that never ran, which is the silent green this whole file exists to prevent.
fn posix_shell() -> Option<&'static str> {
    use std::process::Stdio;
    ["sh", "bash"].into_iter().find(|candidate| {
        Command::new(candidate)
            .arg("-c")
            .arg("exit 0")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    })
}

/// The gate's verdict and everything it printed, or `None` when this host has no POSIX shell.
fn run_gate(root: &Path) -> Option<(bool, String)> {
    let shell = posix_shell()?;
    let output = Command::new(shell)
        .arg(repo_path(SCRIPT))
        .arg(root)
        .output()
        .unwrap_or_else(|err| panic!("failed to run {SCRIPT}: {err}"));
    let mut printed = String::from_utf8_lossy(&output.stdout).into_owned();
    printed.push_str(&String::from_utf8_lossy(&output.stderr));
    Some((output.status.success(), printed))
}

fn unexercised() -> ! {
    panic!(
        "no POSIX shell (`sh` or `bash`) on PATH, so {SCRIPT} could not be exercised. \
         `scripts/check.sh` needs one as well, which means this host cannot run this repository's \
         gate at all; install a POSIX shell (Git Bash on Windows) instead of reading this as a pass"
    );
}

/// A throwaway repository: only the files the gate reads, so a red result can only come from the
/// mutation each test makes.
fn fixture(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for (relative, content) in files {
        let path = dir.path().join(relative);
        std::fs::create_dir_all(path.parent().expect("every fixture path has a parent"))
            .expect("create the fixture directories");
        std::fs::write(&path, content).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    }
    dir
}

fn engine_manifest(version: &str) -> String {
    format!("[package]\nname = \"engine\"\nversion = \"{version}\"\n\n[dependencies]\n")
}

fn lock(engine: Option<&str>) -> String {
    let mut text = String::from("version = 4\n\n[[package]]\nname = \"host\"\nversion = \"2.0.0\"\n");
    if let Some(version) = engine {
        text.push_str("\n[[package]]\nname = \"engine\"\nversion = \"");
        text.push_str(version);
        text.push_str("\"\n");
    }
    text
}

/// The gate's own subject: this repository. A green here is the baseline every other test in this
/// file is a mutation of, so it has to be asserted before the reds mean anything.
#[test]
fn this_repository_lock_agrees_with_its_manifests() {
    let Some((passed, printed)) = run_gate(&repo_path("")) else {
        unexercised()
    };
    assert!(
        passed,
        "the repository's own Cargo.lock must agree with its manifests; {SCRIPT} said:\n{printed}"
    );
    assert!(
        printed.is_empty(),
        "a passing gate must say nothing; it printed:\n{printed}"
    );
}

/// S5, case one: the version moved in the manifest and not in the lock — the exact incident the spec
/// was written for (`chore(engine): move cutver-core to 0.4.0`).
#[test]
fn a_version_that_moved_without_the_lock_goes_red() {
    let dir = fixture(&[
        ("Cargo.toml", ROOT_MANIFEST),
        ("engine/Cargo.toml", &engine_manifest("0.5.0")),
        ("Cargo.lock", &lock(Some("0.4.0"))),
    ]);
    let Some((passed, printed)) = run_gate(dir.path()) else {
        unexercised()
    };
    assert!(
        !passed,
        "a lock recording an older engine must fail the gate, and it passed silently"
    );
    for expected in ["engine", "0.5.0", "0.4.0", "cargo update --workspace"] {
        assert!(
            printed.contains(expected),
            "the failure must name `{expected}` so the reader does not have to diff two files; it printed:\n{printed}"
        );
    }
}

/// S5, case two: a member the lock has never heard of. Cargo's own message for this is the same
/// `cannot update the lock file` that cost a full push-to-red cycle, so the gate has to say which
/// package left the lock behind.
#[test]
fn a_member_absent_from_the_lock_goes_red() {
    let dir = fixture(&[
        ("Cargo.toml", ROOT_MANIFEST),
        ("engine/Cargo.toml", &engine_manifest("0.5.0")),
        ("Cargo.lock", &lock(None)),
    ]);
    let Some((passed, printed)) = run_gate(dir.path()) else {
        unexercised()
    };
    assert!(
        !passed,
        "a lock with no entry for a workspace member must fail the gate"
    );
    assert!(
        printed.contains("engine") && printed.contains("no such package"),
        "the failure must say the member is missing from the lock; it printed:\n{printed}"
    );
}

/// A trailing comment after a table header is legal TOML, and it must not hide the table. Found by a
/// verification pass on the first delivery: the header compared unequal, the member list came back
/// empty, and the gate reported success on a lock that recorded an older version. A shape gate that a
/// comment can switch off is worse than none, because it reads as coverage.
#[test]
fn a_comment_after_a_table_header_does_not_hide_a_moved_version() {
    let root = ROOT_MANIFEST.replace("[workspace]", "[workspace] # crates live here");
    let engine = engine_manifest("0.5.0").replace("[package]", "[package] # the engine");
    let dir = fixture(&[
        ("Cargo.toml", &root),
        ("engine/Cargo.toml", &engine),
        ("Cargo.lock", &lock(Some("0.4.0"))),
    ]);
    let Some((passed, printed)) = run_gate(dir.path()) else {
        unexercised()
    };
    assert!(
        !passed,
        "a recorded 0.4.0 under a 0.5.0 manifest must fail even with comments on the table headers; \
         it printed:\n{printed}"
    );
    assert!(
        printed.contains("0.5.0") && printed.contains("0.4.0"),
        "the failure must name both versions; it printed:\n{printed}"
    );
}

/// A member may inherit its version from the root's `[workspace.package]`. Reading only `[package]
/// version` would fail such a member closed with an empty version in the message — a red on a legal
/// layout, which teaches the next reader to bypass the gate.
#[test]
fn a_member_that_inherits_the_workspace_version_is_compared_against_it() {
    let root = format!("{ROOT_MANIFEST}\n[workspace.package]\nversion = \"0.5.0\"\n");
    let engine = "[package]\nname = \"engine\"\nversion.workspace = true\n";
    let agreeing = fixture(&[
        ("Cargo.toml", &root),
        ("engine/Cargo.toml", engine),
        ("Cargo.lock", &lock(Some("0.5.0"))),
    ]);
    let Some((passed, printed)) = run_gate(agreeing.path()) else {
        unexercised()
    };
    assert!(
        passed,
        "an inherited version that the lock records must pass; the gate printed:\n{printed}"
    );

    let drifted = fixture(&[
        ("Cargo.toml", &root),
        ("engine/Cargo.toml", engine),
        ("Cargo.lock", &lock(Some("0.4.0"))),
    ]);
    let Some((passed, printed)) = run_gate(drifted.path()) else {
        unexercised()
    };
    assert!(!passed, "the inherited 0.5.0 against a locked 0.4.0 must fail the gate");
    assert!(
        printed.contains("0.5.0") && printed.contains("0.4.0"),
        "the failure must name the inherited version and the locked one; it printed:\n{printed}"
    );
}

/// A glob member is legal Cargo, and it must fail closed naming the manifest it could not find. The
/// first delivery expanded it against the caller's working directory and named a package from a
/// different repository; failing closed with a reason is the only honest option when the file cannot
/// be resolved from files alone.
#[test]
fn a_glob_member_fails_closed_instead_of_reaching_outside_the_repository() {
    let root = ROOT_MANIFEST.replace("\"engine\",", "\"crates/*\",");
    let dir = fixture(&[("Cargo.toml", &root), ("Cargo.lock", &lock(None))]);
    let Some((passed, printed)) = run_gate(dir.path()) else {
        unexercised()
    };
    assert!(
        !passed,
        "an unexpanded glob member must fail the gate, not pass it:\n{printed}"
    );
    assert!(
        printed.contains("crates/*") && printed.contains("manifest is missing"),
        "the failure must name the unresolved member and say why; it printed:\n{printed}"
    );
}

/// The control that keeps the reds above honest: the same fixture, agreeing. Without it a gate that
/// failed on every input would pass this file.
#[test]
fn an_agreeing_fixture_passes() {
    let dir = fixture(&[
        ("Cargo.toml", ROOT_MANIFEST),
        ("engine/Cargo.toml", &engine_manifest("0.5.0")),
        ("Cargo.lock", &lock(Some("0.5.0"))),
    ]);
    let Some((passed, printed)) = run_gate(dir.path()) else {
        unexercised()
    };
    assert!(passed, "an agreeing fixture must pass; the gate printed:\n{printed}");
    assert!(
        printed.is_empty(),
        "a passing gate must say nothing; it printed:\n{printed}"
    );
}

/// The first line that is *not* a comment and contains `needle`. Both files quote the failure text
/// this gate exists for, so a bare scan finds `--locked` inside a comment and concludes the gate runs
/// after itself — the assertion would then be about prose instead of about a command.
fn first_code_line(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|line| !line.trim_start().starts_with('#') && line.contains(needle))
        .unwrap_or_else(|| panic!("expected a non-comment line containing {needle:?}"))
}

fn is_code(line: &str, needle: &str) -> bool {
    !line.trim_start().starts_with('#') && line.contains(needle)
}

/// S2 in its own words: "before any CI leg runs a `--locked` command". The first `--locked` command
/// is the failure the gate explains, so a gate placed after it is documentation, not a gate.
#[test]
fn the_local_gate_runs_it_before_the_first_locked_command() {
    let gate = repo_text(GATE);
    let step = first_code_line(&gate, MARKER);
    let locked = first_code_line(&gate, "--locked");
    assert!(
        step < locked,
        "{GATE}: the agreement check is at line {} and the first `--locked` command at line {}. \
         An outdated lock kills cargo while it resolves, so a check that runs after it never runs",
        step + 1,
        locked + 1
    );
}

/// The jobs of a workflow, split the way YAML splits them: a job opens at a two-space `id:` line and
/// runs to the next one. A bare line scan cannot tell one job's steps from another's, and GitHub runs
/// jobs **concurrently** — so a gate in `test` protects nothing in `test-plugins` or in the publish
/// dry run. Every job that runs a `--locked` command carries its own step, before it.
#[test]
fn every_job_that_runs_a_locked_command_runs_the_gate_first() {
    let ci = repo_text(CI);
    let mut jobs: Vec<(String, Vec<&str>)> = Vec::new();
    for line in ci.lines() {
        let is_job_key =
            line.len() > 2 && line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':');
        if is_job_key {
            jobs.push((line.trim().trim_end_matches(':').to_string(), vec![line]));
        } else if let Some((_, body)) = jobs.last_mut() {
            body.push(line);
        }
    }

    let mut checked = 0;
    for (id, body) in &jobs {
        let Some(locked) = body.iter().position(|line| is_code(line, "--locked")) else {
            continue;
        };
        checked += 1;
        let gate = body.iter().position(|line| is_code(line, MARKER)).unwrap_or_else(|| {
            panic!("job `{id}` runs a `--locked` command without running {SCRIPT} in its own steps")
        });
        assert!(
            gate < locked,
            "job `{id}`: the gate is at step line {gate} and the first `--locked` command at {locked}; \
             the lock kills cargo before anything after it runs"
        );
        let block = body[gate.saturating_sub(3)..=gate].join("\n");
        assert!(
            block.contains("shell: bash"),
            "job `{id}`: the step must declare `shell: bash`, or the Windows runner executes it \
             under `pwsh` and the script cannot run; the step reads:\n{block}"
        );
    }
    assert_eq!(
        checked, 4,
        "the workflow has four jobs that run cargo with `--locked` (`docs`, `test`, `test-plugins`, \
         `publish-dry-run`); found {checked}. A new leg needs its own gate step, then this number"
    );
}
