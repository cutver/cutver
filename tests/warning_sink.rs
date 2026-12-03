//! The warning sink: the dedupe a warning needs belongs to the invocation that warns (#438, S7).
//!
//! A `static` set of already-printed sentences is a once-per-process rule wearing a
//! once-per-invocation name. `cutver-mcp` will serve several repositories from one process, and the
//! second repository deserves the warning the first one already got. So the two claims this file
//! holds are the whole point of the sink, and both are observable from outside the crate:
//!
//! - two sinks in one process each report the same deprecation;
//! - one sink reports the same sentence once, however many times it is asked — which is what keeps a
//!   single command that loads its configuration twice warning once.
//!
//! `tests/config_deprecations.rs` owns the rendered channel (the `warning: …` line, the CI
//! annotation, the exit code that does not move); this file owns the rule underneath it.

mod common;

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use common::cutver_command;
use cutver::config::{DEPRECATIONS, Deprecation};
use cutver::warnings::WarningSink;
use tempfile::TempDir;

/// The `[version].source` rename: one real table row, so the sentences under test are the shipped
/// ones instead of a fixture that could drift from the table.
fn row() -> &'static Deprecation {
    DEPRECATIONS
        .iter()
        .find(|row| row.spelling == "source")
        .expect("the `[version].source` rename is part of the deprecation table")
}

/// One invocation's sink, and the sentences it decided to report.
fn invocation() -> (WarningSink, Rc<RefCell<Vec<String>>>) {
    let reported = Rc::new(RefCell::new(Vec::new()));
    let collected = Rc::clone(&reported);
    let sink = WarningSink::new(move |message: &str| collected.borrow_mut().push(message.to_string()));
    (sink, reported)
}

/// The sentences one sink reported, in the order it reported them.
fn sentences(reported: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
    reported.borrow().clone()
}

#[test]
fn two_sinks_in_one_process_each_report_the_same_deprecation() {
    let (first, first_reported) = invocation();
    let (second, second_reported) = invocation();

    first.deprecations(&[row()]);
    second.deprecations(&[row()]);

    assert_eq!(
        sentences(&first_reported),
        vec![row().message()],
        "the invocation that loaded the document reports the deprecation"
    );
    assert_eq!(
        sentences(&second_reported),
        vec![row().message()],
        "a second invocation in the same process — another repository on the same host — is warned too, \
         because the first one warning does not speak for it"
    );
}

#[test]
fn one_sink_reports_the_same_sentence_once() {
    let (sink, reported) = invocation();

    sink.deprecations(&[row()]);
    sink.deprecations(&[row()]);
    sink.deprecations(&[row(), row()]);

    assert_eq!(
        sentences(&reported),
        vec![row().message()],
        "one invocation warns once, whether the document was loaded twice or the spelling scanned twice"
    );
}

/// The invocation scope the CLI gives it: `changelog latest` loads `cutver.toml` twice — once to
/// resolve the changelog path and once for the read itself — and a per-load sink would warn twice
/// about the same spelling. The process is the wrong scope, but so is the load: the run is.
#[test]
fn one_command_that_loads_its_configuration_twice_warns_once() {
    let dir = TempDir::new().expect("a temporary workspace");
    fs::write(
        dir.path().join("cutver.toml"),
        "[version]\nsource = \"package.json\"\n\n[[manifest]]\npath = \"package.json\"\nkind = \"json\"\nfield = \"version\"\n\n[changelog]\npath = \"CHANGELOG.md\"\n",
    )
    .expect("writing cutver.toml");
    fs::write(dir.path().join("package.json"), "{\n  \"version\": \"1.2.3\"\n}\n").expect("writing package.json");
    fs::write(
        dir.path().join("CHANGELOG.md"),
        "# Changelog\n\n## [1.2.3] - 2026-01-01\n\n- Released\n",
    )
    .expect("writing CHANGELOG.md");

    let output = cutver_command(dir.path())
        .args(["changelog", "latest"])
        .output()
        .expect("failed to execute the cutver binary");

    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(
        stderr
            .lines()
            .filter(|line| *line == format!("warning: {}", row().message()))
            .count(),
        1,
        "one run warns once, however many times it reads the document; stderr: {stderr}"
    );
}
