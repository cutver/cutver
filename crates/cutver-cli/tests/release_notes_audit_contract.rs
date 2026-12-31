//! T8 of `odd/tasks/release-notes-gates.md`: `release-notes-audit.yml` shipped without a test (L10).
//!
//! The audit is the half of the notes contract that does not gate anything, which makes it the half
//! nobody notices is gone: a deleted trigger, a `fetch-depth: 1` checkout or a widened permission block
//! turns it into a green run that reports nothing. These assertions pin what the workflow has to keep,
//! not how it is written.

use std::path::PathBuf;

fn workflow() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(".github/workflows/release-notes-audit.yml");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    // Line endings are a checkout setting, not content (same reason as `release_pipeline_contract.rs`).
    raw.replace("\r\n", "\n")
}

/// The `on:` block, up to the next top-level key.
fn triggers(workflow: &str) -> &str {
    let start = workflow
        .find("\non:\n")
        .expect("the workflow must declare its triggers")
        + 1;
    let rest = &workflow[start..];
    let end = rest[4..].find("\n\n").map(|at| at + 4).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn the_audit_runs_when_a_release_is_published_on_demand_and_weekly() {
    let workflow = workflow();
    let triggers = triggers(&workflow);

    assert!(
        triggers.contains("release:\n    types: [published]"),
        "a published release is the one event that reports a tag as it is cut: {triggers}"
    );
    assert!(
        triggers.contains("workflow_dispatch:"),
        "the maintainer must be able to sweep on demand: {triggers}"
    );
    assert!(
        triggers.contains("schedule:"),
        "the sweep is what catches history published while the workflow did not run: {triggers}"
    );
    assert!(
        triggers.contains("- cron: "),
        "a schedule with no cron never fires: {triggers}"
    );
}

/// The `permissions:` block, up to the next top-level key.
fn permissions(workflow: &str) -> &str {
    let start = workflow
        .find("\npermissions:\n")
        .expect("the workflow must declare its permissions")
        + 1;
    let rest = &workflow[start..];
    let end = rest.find("\n\n").unwrap_or(rest.len());
    &rest[..end]
}

/// The workflow's shell lines, with comments dropped: prose may quote a token the code must not use.
fn code_lines(workflow: &str) -> Vec<&str> {
    workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect()
}

#[test]
fn the_audit_reads_the_repository_and_writes_nothing_but_its_summary() {
    let workflow = workflow();

    assert_eq!(
        permissions(&workflow),
        "permissions:\n  contents: read",
        "one read-only grant: the report is the run summary, so no write permission is needed"
    );
    assert!(
        !code_lines(&workflow).iter().any(|line| line.contains("issues:")),
        "a rolling issue per missing tag was rejected on purpose (T5): dozens nobody closes, for a report nobody reads there"
    );
    assert!(
        workflow.contains("fetch-depth: 0"),
        "the inventory is the tag list, so a shallow checkout would audit nothing and report a clean repository"
    );
    assert!(
        workflow.contains("$GITHUB_STEP_SUMMARY"),
        "the findings land in the run summary, which is where a reader looks after a red or scheduled run"
    );
}

#[test]
fn only_the_tag_published_right_now_fails_the_run() {
    let workflow = workflow();
    let error = workflow
        .find("::error::")
        .expect("a missing file for the tag just published is the failure this workflow reports");
    let warning = workflow
        .find("::warning::")
        .expect("a sweep that found gaps reports them without failing an unrelated run");

    assert!(
        error < warning,
        "the published-tag failure is decided before the sweep warning, so a release-triggered run ends on its own verdict"
    );
    assert!(
        workflow[error..].contains("exit 1"),
        "the published tag exits non-zero: the release body and its notes are the same file"
    );
    assert!(
        workflow.contains("PUBLISHED_TAG: ${{ github.event.release.tag_name }}"),
        "the failure is keyed to the tag the event names, never to the whole inventory"
    );
}

#[test]
fn the_audit_and_the_gate_agree_about_what_an_empty_file_is() {
    let workflow = workflow();
    let notes_dir = workflow
        .find("NOTES_DIR: .github/releases")
        .expect("the default directory the gate uses is the one the audit reads");

    assert!(notes_dir < workflow.len());
    let blanks = code_lines(&workflow)
        .iter()
        .filter(|line| line.contains("grep -q '[^[:space:]]'"))
        .count();
    assert_eq!(
        blanks, 2,
        "the published tag and the inventory apply the same non-blank test `release.yml` applies"
    );
}
