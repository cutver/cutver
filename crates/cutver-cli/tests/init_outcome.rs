//! `cutver init` as a computation instead of a renderer (#438, S8).
//!
//! `cutver init` used to be a domain function that printed: about fifteen `println!` calls, the
//! `--json` envelope and the next-step advice all lived under `crates/cutver-core/src/init/`, so a library consumer
//! driving `init` inherited stdout and could read nothing the run found or wrote. This file states
//! the claim from outside the crate: the entry point **returns** the run — the manifests discovery
//! found, the primary source of truth, the files it wrote and whether it wrote them — and renders
//! nothing at all.
//!
//! An integration test is the honest proof, as in `tests/plan_surface.rs`: it links `cutver` as an
//! outside crate, so a field left `pub(crate)` is a compile error instead of a passing assertion.
//! The "renders nothing" half is a property of the source rather than of a captured stream — nothing
//! can be captured from a function that never opens one — so the last test holds `crates/cutver-core/src/init/**` to
//! carrying no print macro at all, which is what keeps the two claims from drifting apart later.

mod common;

use std::path::{Path, PathBuf};

use common::{CARGO_TOML, FixtureGuard, PACKAGE_JSON};
use cutver::init::{InitError, InitKind, InitOutcome, run_init};
use cutver::warnings::WarningSink;

/// A sink that renders nothing: these tests read what `init` returned, never a warning.
fn quiet() -> WarningSink {
    WarningSink::new(|_: &str| {})
}

/// One `cutver init` through the public entry point.
///
/// There is no channel argument to pass: the run reports what it did, and how to show it is the
/// caller's business — that is the whole of S8. `force` stays off, because every refusal below is a
/// refusal the caller reads as data instead of as a half-printed success block.
fn init(dir: &Path, update: bool, no_template: bool, dry_run: bool) -> Result<InitOutcome, InitError> {
    run_init(&quiet(), Some(dir.to_path_buf()), update, false, no_template, dry_run)
}

/// The path of every manifest the run reports, in the order the configuration declares them.
fn manifest_paths(outcome: &InitOutcome) -> Vec<&str> {
    outcome
        .manifests
        .iter()
        .map(|manifest| manifest.path.as_str())
        .collect()
}

/// A directory compared as a directory: one file has more than one honest spelling, and which one a
/// caller holds is not part of this contract.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|err| panic!("the path must exist, {} failed: {err}", path.display()))
}

/// S8: a fresh run returns the manifests it discovered, the primary source of truth, and the files
/// it wrote — each of which exists on disk, so the value describes the run instead of promising one.
#[test]
fn a_fresh_run_returns_what_it_discovered_and_wrote() {
    let guard = FixtureGuard::new("init-outcome-fresh");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);

    let outcome = init(&fixture.dir, false, false, false).expect("an empty directory has nothing to refuse");

    assert_eq!(
        manifest_paths(&outcome),
        vec!["package.json", "Cargo.toml"],
        "the outcome names every manifest discovery found, in the order the configuration declares them"
    );
    assert_eq!(
        outcome.primary.as_deref(),
        Some("package.json"),
        "the primary source of truth is the first manifest the generated configuration declares"
    );
    assert_eq!(
        outcome.written,
        vec!["cutver.toml", "CHANGELOG.md", ".github/templates/cutver/RELEASE.md"],
        "a fresh scaffold writes the configuration, the changelog and the release template"
    );
    for file in &outcome.written {
        assert!(
            fixture.dir.join(file).is_file(),
            "`{file}` is reported as written, so it must exist on disk"
        );
    }
    assert!(!outcome.dry_run, "a run that wrote its files is not a rehearsal");
    assert!(
        matches!(outcome.kind, InitKind::Fresh),
        "a run over a directory with no configuration is the fresh shape"
    );
    assert_eq!(
        resolved(&outcome.target_dir),
        resolved(&fixture.dir),
        "the outcome names the directory it initialized"
    );
}

/// S8: the `--no-template` decision is the run's, not the renderer's — the file list says what was
/// written either way, so a consumer does not have to re-derive it from the flags it passed.
#[test]
fn the_returned_files_follow_the_scaffold_flags() {
    let guard = FixtureGuard::new("init-outcome-no-template");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);

    let outcome = init(&fixture.dir, false, true, false).expect("an empty directory has nothing to refuse");

    assert_eq!(
        outcome.written,
        vec!["cutver.toml", "CHANGELOG.md"],
        "`--no-template` scaffolds two files, and the outcome is where that is observable"
    );
    assert!(
        !fixture.dir.join(".github").exists(),
        "the template directory is absent when the run was told to skip it"
    );
}

/// S8: an `--update` reports the manifests it appended, and only the configuration it appended to.
#[test]
fn an_update_returns_the_manifests_it_appended() {
    let guard = FixtureGuard::new("init-outcome-update");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write(
        "crates/nested/Cargo.toml",
        "[package]\nname = \"nested\"\nversion = \"1.2.3\"\n",
    );
    fixture.write(
        "cutver.toml",
        r#"[version]
strategy = "conventional"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
"#,
    );

    let outcome = init(&fixture.dir, true, false, false).expect("a configuration the update can append to");

    let InitKind::Updated { added } = &outcome.kind else {
        panic!("an `--update` reports the update shape");
    };
    let added: Vec<&str> = added.iter().map(|manifest| manifest.path.as_str()).collect();
    assert_eq!(
        added,
        vec!["crates/nested/Cargo.toml"],
        "the outcome names exactly the manifests the append added"
    );
    assert_eq!(
        outcome.primary.as_deref(),
        Some("Cargo.toml"),
        "the primary is the source of truth of the configuration that already existed"
    );
    assert_eq!(
        outcome.written,
        vec!["cutver.toml"],
        "an update writes no scaffold, so it claims no file but the configuration"
    );
    assert!(
        fixture
            .read("cutver.toml")
            .contains("path = \"crates/nested/Cargo.toml\""),
        "the outcome describes the file the run actually appended to"
    );
    assert!(
        !fixture.dir.join("CHANGELOG.md").exists(),
        "an update writes no changelog, and the outcome must not claim one"
    );
}

/// S8: an update that found nothing is a value too — no file written, no manifest added — instead of
/// a sentence only a human can read.
#[test]
fn an_update_that_found_nothing_returns_nothing_written() {
    let guard = FixtureGuard::new("init-outcome-update-noop");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    let configuration = r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
"#;
    fixture.write("cutver.toml", configuration);

    let outcome = init(&fixture.dir, true, false, false).expect("a configuration whose manifests are declared already");

    let InitKind::Updated { added } = &outcome.kind else {
        panic!("an `--update` reports the update shape");
    };
    assert!(
        added.is_empty(),
        "nothing was discovered that the document did not declare"
    );
    assert!(
        outcome.written.is_empty(),
        "an update that appended nothing wrote nothing, and says so"
    );
    assert_eq!(
        fixture.read("cutver.toml"),
        configuration,
        "the configuration is byte for byte what it was"
    );
}

/// ADR-0006 rule 1, as a value: a rehearsal reports the plan it would carry out and touches no file.
#[test]
fn a_dry_run_returns_the_plan_and_writes_nothing() {
    let guard = FixtureGuard::new("init-outcome-dry-run");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);

    let outcome = init(&fixture.dir, false, false, true).expect("a rehearsal of a run that would succeed");

    assert!(outcome.dry_run, "the outcome says the run was a rehearsal");
    assert_eq!(
        outcome.written,
        vec!["cutver.toml", "CHANGELOG.md", ".github/templates/cutver/RELEASE.md"],
        "the rehearsal names the files the real run would write, in the same order"
    );
    for file in &outcome.written {
        assert!(
            !fixture.dir.join(file).exists(),
            "`{file}` is reported by a rehearsal, so it must stay absent from disk"
        );
    }

    let real = init(&fixture.dir, false, false, false).expect("the run the rehearsal described");
    assert_eq!(
        real.written, outcome.written,
        "the run writes exactly the plan its rehearsal reported"
    );
}

/// S8: a refusal is an `Err`, and a refused run touches nothing — no directory, no changelog, no
/// partial file. The caller decides what to print, so there is no success block to print first.
#[test]
fn a_refusal_returns_an_error_and_writes_nothing() {
    let guard = FixtureGuard::new("init-outcome-refusal");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("cutver.toml", "# custom existing\n");

    let error = init(&fixture.dir, false, false, false).expect_err("an existing configuration is a collision");

    assert!(
        matches!(error, InitError::AlreadyExists { .. }),
        "the refusal names the collision a caller can act on, found {error:?}"
    );
    assert_eq!(
        fixture.read("cutver.toml"),
        "# custom existing\n",
        "the configuration the run refused to overwrite is untouched"
    );
    assert!(
        !fixture.dir.join("CHANGELOG.md").exists(),
        "a refusal writes no changelog"
    );
    assert!(!fixture.dir.join(".github").exists(), "a refusal writes no scaffold");
}

/// S8: the entry point returns instead of printing, and the way that stays true is that no file under
/// `crates/cutver-core/src/init/` carries a print macro at all. A test can capture nothing from a function that never
/// opens a stream, so this is the property itself: rendering lives in the CLI layer, where a channel
/// is chosen, and the engine has none.
#[test]
fn the_init_engine_carries_no_print_macro() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/init");
    let mut offenders: Vec<String> = Vec::new();
    collect_printers(&root, &mut offenders);
    assert!(
        offenders.is_empty(),
        "`crates/cutver-core/src/init/**` computes a run and renders nothing (#438, S8): the summary belongs to the CLI \
         layer, which is the only layer that knows which channel the invocation asked for. These \
         lines still print: {offenders:?}"
    );
}

/// Every print macro under `dir`, with its repository-relative path and line, in a stable order.
fn collect_printers(dir: &Path, offenders: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_printers(&path, offenders);
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            if ["println!", "print!", "eprintln!", "eprint!"]
                .iter()
                .any(|macros| code.contains(macros))
            {
                offenders.push(format!("{}:{} {code}", path.display(), number + 1));
            }
        }
    }
}
