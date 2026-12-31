//! The bytes `cutver config init` prints, held where they are produced.
//!
//! The channel is a rendering of `cutver::init::InitOutcome` (#438, S8), so the summary is built as a
//! string and compared as a string: a byte that moved, a blank line that went missing, a `✔` that
//! became a `ℹ` fails here without a process, a fixture or a captured stream. The integration suites
//! (`tests/attest_init_json.rs`, `tests/e2e_init.rs`) keep proving the same bytes reach the right
//! stream of the real binary; this file proves which bytes they are.
//!
//! The last test is the freshness rule for the first-run advice, which used to live in
//! `crates/cutver-core/src/init/scaffold/tests.rs`: the sentences are the channel's business now, so the check moved
//! with them.

use std::path::PathBuf;

use super::*;

/// The directory the summaries below name. A literal, so the expected bytes stay one `assert_eq!`
/// instead of a format string that can drift with the assertion.
const TARGET: &str = "fixtures/app";

fn manifest(path: &str, kind: DiscoveredKind, is_root: bool) -> DiscoveredManifest {
    DiscoveredManifest {
        path: path.to_string(),
        is_root,
        kind,
    }
}

fn cargo_package(path: &str) -> DiscoveredManifest {
    manifest(path, DiscoveredKind::CargoPackage, true)
}

fn json_version(path: &str) -> DiscoveredManifest {
    manifest(
        path,
        DiscoveredKind::Json {
            field: "version".into(),
        },
        true,
    )
}

/// A fresh run's outcome, with the files it wrote.
fn fresh(manifests: Vec<DiscoveredManifest>, written: &[&str], dry_run: bool) -> InitOutcome {
    let primary = manifests.first().map(|manifest| manifest.path.clone());
    InitOutcome {
        manifests,
        primary,
        written: written.iter().map(|file| file.to_string()).collect(),
        target_dir: PathBuf::from(TARGET),
        kind: InitKind::Fresh,
        dry_run,
    }
}

/// An `--update`'s outcome, with the manifests it appended.
fn updated(added: Vec<DiscoveredManifest>, written: &[&str], dry_run: bool) -> InitOutcome {
    InitOutcome {
        manifests: added.clone(),
        primary: Some("Cargo.toml".to_string()),
        written: written.iter().map(|file| file.to_string()).collect(),
        target_dir: PathBuf::from(TARGET),
        kind: InitKind::Updated { added },
        dry_run,
    }
}

#[test]
fn a_fresh_run_prints_the_summary_init_always_printed() {
    let outcome = fresh(
        vec![json_version("package.json"), cargo_package("Cargo.toml")],
        &["cutver.toml", "CHANGELOG.md", ".github/templates/cutver/RELEASE.md"],
        false,
    );

    let expected = "\
✔ Initialized cutver configuration in fixtures/app

Discovered manifests:
  ✔ package.json (json: version) [primary source of truth]
  ✔ Cargo.toml (cargo-package)

Created files:
  ✔ cutver.toml
  ✔ CHANGELOG.md
  ✔ .github/templates/cutver/RELEASE.md

Next steps:
  1. Validate your configuration:
     cutver doctor
  2. Read the release before it happens:
     cutver release plan
  3. Cut it in two phases, so the artifacts can be verified in between:
     cutver release bump --defer-publish
";

    assert_eq!(render_human(&outcome), expected);
}

/// A directory where nothing was detected: the `⚠` branch, whose text is a different promise — the
/// configuration exists, the manifests have to be declared by hand.
#[test]
fn a_fresh_run_with_no_manifest_prints_the_starter_summary() {
    let outcome = fresh(vec![], &["cutver.toml", "CHANGELOG.md"], false);

    let expected = "\
⚠ Initialized cutver in fixtures/app

No package manifests were automatically discovered.
A starter configuration has been created. Declare your manifests under [[manifest]].

Created files:
  ✔ cutver.toml
  ✔ CHANGELOG.md

Next steps:
  1. Validate your configuration:
     cutver doctor
  2. Read the release before it happens:
     cutver release plan
  3. Cut it in two phases, so the artifacts can be verified in between:
     cutver release bump --defer-publish
";

    assert_eq!(render_human(&outcome), expected);
}

/// ADR-0006 rule 1: a rehearsal speaks in the conditional and recommends the command that writes,
/// never the steps that would need the configuration it did not create.
#[test]
fn a_fresh_dry_run_prints_the_conditional_and_only_the_command_that_writes() {
    let outcome = fresh(
        vec![json_version("package.json")],
        &["cutver.toml", "CHANGELOG.md", ".github/templates/cutver/RELEASE.md"],
        true,
    );

    let expected = "\
✔ Would initialize cutver configuration in fixtures/app

Discovered manifests:
  ✔ package.json (json: version) [primary source of truth]

Would create files:
  ✔ cutver.toml
  ✔ CHANGELOG.md
  ✔ .github/templates/cutver/RELEASE.md

No files were written. Run 'cutver config init' to write them.
";

    assert_eq!(render_human(&outcome), expected);
}

#[test]
fn a_fresh_dry_run_with_no_manifest_states_the_conditional_starter_sentence() {
    let outcome = fresh(vec![], &["cutver.toml"], true);

    let expected = "\
⚠ Would initialize cutver in fixtures/app

No package manifests were automatically discovered.
A starter configuration would have been created. Declare your manifests under [[manifest]].

Would create files:
  ✔ cutver.toml

No files were written. Run 'cutver config init' to write them.
";

    assert_eq!(render_human(&outcome), expected);
}

#[test]
fn an_update_prints_the_manifests_it_appended() {
    let outcome = updated(vec![cargo_package("crates/nested/Cargo.toml")], &["cutver.toml"], false);

    let expected = "\
✔ Updated cutver.toml with 1 new manifest(s):

  ✔ crates/nested/Cargo.toml (cargo-package)

Next steps:
  1. Validate your configuration:
     cutver doctor
  2. Read the release before it happens:
     cutver release plan
  3. Cut it in two phases, so the artifacts can be verified in between:
     cutver release bump --defer-publish
";

    assert_eq!(render_human(&outcome), expected);
}

/// The no-op branch is one line and no blank line after it, which is what makes `--update` idempotent
/// on a script that reads the summary.
#[test]
fn an_update_that_appended_nothing_prints_one_line() {
    let outcome = updated(vec![], &[], false);

    assert_eq!(
        render_human(&outcome),
        "ℹ cutver.toml is already up to date (no new manifests discovered).\n"
    );
}

#[test]
fn an_update_dry_run_prints_the_conditional_and_only_the_command_that_writes() {
    let outcome = updated(vec![cargo_package("crates/nested/Cargo.toml")], &["cutver.toml"], true);

    let expected = "\
✔ Would update cutver.toml with 1 new manifest(s):

  ✔ crates/nested/Cargo.toml (cargo-package)

No files were written. Run 'cutver config init --update' to write them.
";

    assert_eq!(render_human(&outcome), expected);
}

/// `--json` is one compact object with `schemaVersion` first, and the keys follow in the order the
/// description promises: the manifests, the primary source of truth, the files, and the flag.
#[test]
fn the_machine_channel_is_one_versioned_object_with_the_version_first() {
    let outcome = fresh(
        vec![json_version("package.json"), cargo_package("Cargo.toml")],
        &["cutver.toml", "CHANGELOG.md"],
        false,
    );

    assert_eq!(
        render_json(&outcome).expect("the outcome serializes"),
        r#"{"schemaVersion":1,"manifests":[{"path":"package.json","is_root":true,"kind":"json"},{"path":"Cargo.toml","is_root":true,"kind":"cargo-package"}],"primary":"package.json","files_written":["cutver.toml","CHANGELOG.md"],"dry_run":false}"#
    );
}

/// The two lists a consumer reads before it assumes anything: a rehearsal writes nothing, and an
/// update that appended nothing claims nothing.
#[test]
fn the_machine_channel_reports_a_rehearsal_and_an_empty_update_as_data() {
    let rehearsal = fresh(vec![], &["cutver.toml"], true);
    assert_eq!(
        render_json(&rehearsal).expect("the outcome serializes"),
        r#"{"schemaVersion":1,"manifests":[],"primary":null,"files_written":["cutver.toml"],"dry_run":true}"#
    );

    let noop = updated(vec![], &[], false);
    assert_eq!(
        render_json(&noop).expect("the outcome serializes"),
        r#"{"schemaVersion":1,"manifests":[],"primary":"Cargo.toml","files_written":[],"dry_run":false}"#
    );
}

/// The freshness rule applied to a command's own output: the first-run page sends the reader to
/// `plan` and then to a two-phase release, so `cutver config init` may not still recommend the single-command
/// dry run. Without this, the page and the CLI drift apart silently and the more authoritative of the
/// two — the binary the reader just ran — teaches the older flow.
#[test]
fn the_next_steps_recommend_the_flow_the_first_run_page_teaches() {
    let printed = NEXT_STEPS.join("\n");
    assert!(
        printed.contains("cutver doctor"),
        "the first step validates the configuration: {printed}"
    );
    assert!(
        printed.contains("cutver release plan"),
        "reading the plan comes before anything mutates, which is what the first-run page teaches: {printed}"
    );
    assert!(
        printed.contains("cutver release bump --defer-publish"),
        "the last step is the two-phase release, so the artifacts can be verified between the commit \
         and the tag: {printed}"
    );
    assert!(
        !printed.contains("--dry-run"),
        "the single-command dry run is no longer the recommended first step: {printed}"
    );
}
