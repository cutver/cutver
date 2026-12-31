//! Source line budget over `src/**/*.rs` and `crates/*/src/**/*.rs`: `CONTRACT.md`, Pillar V.4's hard
//! ceiling of 400 lines, enforced as a ratchet instead of a wish. The crate roots are measured from
//! the day they exist, because code that escapes a ceiling by moving house is not inside the ceiling.
//!
//! Three budgets live here, and only the first is about production source:
//!
//! - `CEILING`: 400 lines per production file, a ratchet over the recorded allowance;
//! - `ENTRY_CEILING`: 50 lines for `src/main.rs`, which parses arguments and delegates, nothing else;
//! - `SUITE_CEILING`: 500 lines per `tests/e2e_*.rs` domain suite, a ratchet whose allowance is the
//!   five suites that were already over it.
//!
//! The entry point and the suites were governed by prose until an audit found them outside every
//! walk: a number a test cannot see is a number review has to remember, and review forgets.
//!
//! Sixteen files were already over the ceiling when this landed, the worst at 1308 lines
//! (`odd/tasks/cutver-local-gate.md` L6: enforce the ceiling, do not remediate it — refactoring them
//! mid-roadmap would produce two enormous diffs that build nothing). So the ceiling binds in three
//! directions, and only tightens:
//!
//! - a file over the ceiling that is not in [`ALLOWLIST`] fails, naming it and its count;
//! - an allowlisted file that grows past the count recorded for it fails: the recorded number is a
//!   cap, never a target to raise;
//! - an allowlisted file that now fits inside the ceiling fails until its entry is deleted, so the
//!   allowlist can shrink but never grow.
//!
//! The 350-line facade trigger in the same contract clause is deliberately *not* mechanical:
//! whether `foo.rs` should decompose into `foo.rs` + `foo/` depends on where its seams are, and
//! choosing a decomposition is a human judgement no line count can make. The ratchet owns arithmetic
//! at `cargo test` time; the facade rule stays with review.
//!
//! Sibling of `tests/ci_workflow_contract.rs`, which mirrors `ci.yml`'s documentation ceiling the same
//! way: same file walking, no network, no workflow step. Covers S4.

use std::path::{Path, PathBuf};

/// `CONTRACT.md` — production source files target <= 300 lines with a strict hard ceiling of 400.
const CEILING: usize = 400;

/// `CONTRACT.md` — the CLI entry point parses arguments and delegates immediately; 50 lines, ideal 20.
const ENTRY_CEILING: usize = 50;

/// `CONTRACT.md` — 500 lines per integration domain suite (`tests/e2e_*.rs`), a ratchet.
const SUITE_CEILING: usize = 500;

/// Every `tests/e2e_*.rs` suite that was already over [`SUITE_CEILING`] when the ratchet landed, with
/// its line count on that commit. Sorted by path; the same three directions bind it as [`ALLOWLIST`].
const SUITE_ALLOWLIST: [(&str, usize); 5] = [
    ("crates/cutver-cli/tests/e2e_bump.rs", 1182),
    ("crates/cutver-cli/tests/e2e_changelog_cli.rs", 673),
    ("crates/cutver-cli/tests/e2e_changelog_template.rs", 509),
    ("crates/cutver-cli/tests/e2e_lifecycle.rs", 1110),
    ("crates/cutver-cli/tests/e2e_plan.rs", 1087),
];

/// Every file that was already over the ceiling when the ratchet landed, with the line count it had
/// on that commit. Sorted by path, so a reviewer diffing this table sees one insertion or one deletion
/// per file.
const ALLOWLIST: [(&str, usize); 13] = [
    ("crates/cutver-cli/src/cli/args/tests.rs", 738),
    ("crates/cutver-cli/src/cli/runner/tests.rs", 950),
    ("crates/cutver-core/src/changelog/context/tests.rs", 1308),
    ("crates/cutver-core/src/changelog/extract/tests.rs", 563),
    ("crates/cutver-core/src/changelog/render/tests.rs", 755),
    ("crates/cutver-core/src/config/discovery.rs", 467),
    ("crates/cutver-core/src/config/path.rs", 464),
    ("crates/cutver-core/src/config/types.rs", 661),
    ("crates/cutver-core/src/config/validation.rs", 636),
    ("crates/cutver-core/src/git/tests.rs", 1267),
    ("crates/cutver-core/src/plugin/manage/restore.rs", 408),
    ("crates/cutver-core/src/plugin/manage/update.rs", 405),
    ("crates/cutver-core/src/plugin/manager/tests.rs", 719),
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

/// Repository-relative, always with `/`, so the allowlist reads the same on every host.
fn repo_relative(path: &Path) -> String {
    path.strip_prefix(repo_root())
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<String>>()
        .join("/")
}

fn line_count(path: &Path) -> usize {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("a source file must be readable, {} failed: {err}", path.display()));
    text.lines().count()
}

/// Every `crates/*/src/**/*.rs` file, with its line count, sorted by path.
fn source_files() -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for root in crate_source_roots() {
        collect_sources(&root, &mut found);
    }
    found.sort();
    found
}

/// `crates/*/src`, sorted. A crate's `tests/` and `benches/` stay out: the ceiling governs
/// production source, and mirroring the whole subtree would govern test scaffolding nobody ships.
fn crate_source_roots() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(repo_root().join("crates")) else {
        return Vec::new();
    };
    let mut roots: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path().join("src"))
        .filter(|root| root.is_dir())
        .collect();
    roots.sort();
    roots
}

fn collect_sources(dir: &Path, found: &mut Vec<(String, usize)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, found);
            continue;
        }
        if path.extension().is_some_and(|extension| extension == "rs") {
            found.push((repo_relative(&path), line_count(&path)));
        }
    }
}

/// The cap recorded for a path, if any.
fn recorded(name: &str) -> Option<usize> {
    ALLOWLIST
        .iter()
        .find(|(allowed, _)| *allowed == name)
        .map(|(_, cap)| *cap)
}

/// Every `crates/<name>` directory that declares a `Cargo.toml`, repository-relative, sorted. Read
/// from the manifests rather than from the walk, so this list cannot agree with a broken walk by
/// construction.
fn declared_crates() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(repo_root().join("crates")) else {
        return Vec::new();
    };
    let mut declared: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| dir.join("Cargo.toml").is_file())
        .map(|dir| repo_relative(&dir))
        .collect();
    declared.sort();
    declared
}

#[test]
fn every_declared_crate_is_measured() {
    let measured: Vec<String> = source_files().into_iter().map(|(name, _)| name).collect();
    let unmeasured: Vec<String> = declared_crates()
        .into_iter()
        .filter(|declared| {
            !measured
                .iter()
                .any(|name| name.starts_with(&format!("{declared}/src/")))
        })
        .collect();
    assert!(
        unmeasured.is_empty(),
        "a crate that declares a Cargo.toml holds production source too, and the {CEILING}-line \
         ceiling (CONTRACT.md, Pillar V.4) has to reach it: these crates contribute no measured file: \
         {unmeasured:?}. Seed each crate's `src` in `source_files()` before moving code into a new \
         crate, or the move escapes the ceiling it was meant to obey"
    );
}

#[test]
fn no_source_file_climbs_over_the_ceiling() {
    let over: Vec<String> = source_files()
        .into_iter()
        .filter(|(name, lines)| *lines > CEILING && recorded(name).is_none())
        .map(|(name, lines)| format!("{name} has {lines}"))
        .collect();
    assert!(
        over.is_empty(),
        "the hard ceiling is {CEILING} lines (CONTRACT.md, Pillar V.4); these files are over it and are not \
         allowlisted: {over:?}. Decompose one into `foo.rs` + `foo/` (the Facade pattern) or move code \
         out of it. Adding it to ALLOWLIST is not the fix: the allowlist exists only for debt that \
         predates the ratchet, and it can never grow"
    );
}

#[test]
fn an_allowlisted_file_may_not_grow() {
    let grown: Vec<String> = ALLOWLIST
        .iter()
        .filter_map(|(name, cap)| {
            let lines = line_count(&repo_root().join(name));
            (lines > *cap).then(|| format!("{name} was {cap}, is now {lines}"))
        })
        .collect();
    assert!(
        grown.is_empty(),
        "an allowlisted file may shrink but never grow: the recorded count is a cap (CONTRACT.md, Pillar V.4) \
         and this ratchet only tightens. Pull each file back to at most its recorded count: {grown:?}. \
         If the file now fits inside the {CEILING}-line ceiling, delete its ALLOWLIST entry instead of \
         raising it"
    );
}

#[test]
fn the_allowlist_may_only_shrink() {
    let mut stale: Vec<String> = Vec::new();
    for (name, cap) in ALLOWLIST {
        let path = repo_root().join(name);
        if !path.is_file() {
            stale.push(format!("{name} no longer exists and is still allowlisted for {cap}"));
            continue;
        }
        let lines = line_count(&path);
        if lines <= CEILING {
            stale.push(format!(
                "{name} is {lines}, inside the {CEILING}-line ceiling, still allowlisted for {cap}"
            ));
        }
    }
    assert!(
        stale.is_empty(),
        "the allowlist may only shrink; these entries have to go: {stale:?}. A file that fits inside \
         the {CEILING}-line ceiling (CONTRACT.md, Pillar V.4) is no longer debt, so delete its ALLOWLIST entry \
         in the same commit that shrank it — leaving it there hands the next change a budget nobody \
         approved"
    );
}

/// Every `tests/e2e_*.rs` domain suite, repository-relative, sorted, with its line count.
///
/// The prefix is the marker, and the exemption is deliberate: `tests/freeze_scope_list.rs` pins
/// `CONTRACT.md` rather than exercising a domain through the CLI, so the ceiling (CONTRACT.md,
/// Pillar V.4) does not reach it. Widening the walk to every file under `tests/` is a decision about
/// what the rule is for, not a defect in this filter — so it is written down here instead of implied.
fn integration_suites() -> Vec<(String, usize)> {
    let Ok(entries) = std::fs::read_dir(repo_root().join("crates/cutver-cli/tests")) else {
        return Vec::new();
    };
    let mut found: Vec<(String, usize)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "rs")
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("e2e_"))
        })
        .map(|path| (repo_relative(&path), line_count(&path)))
        .collect();
    found.sort();
    found
}

/// The cap recorded for an integration suite, if any.
fn recorded_suite(name: &str) -> Option<usize> {
    SUITE_ALLOWLIST
        .iter()
        .find(|(allowed, _)| *allowed == name)
        .map(|(_, cap)| *cap)
}

#[test]
fn the_entry_point_stays_thin() {
    let lines = line_count(&repo_root().join("crates/cutver-cli/src/main.rs"));
    assert!(
        lines <= ENTRY_CEILING,
        "the CLI entry point is {lines} lines and the budget is {ENTRY_CEILING} (CONTRACT.md, Pillar \
         V.4): `main.rs` parses arguments and delegates immediately to runner dispatch, and every \
         line past that belongs in a module that can be tested without a binary"
    );
}

#[test]
fn no_domain_suite_climbs_over_the_ceiling() {
    let over: Vec<String> = integration_suites()
        .into_iter()
        .filter(|(name, lines)| *lines > SUITE_CEILING && recorded_suite(name).is_none())
        .map(|(name, lines)| format!("{name} has {lines}"))
        .collect();
    assert!(
        over.is_empty(),
        "the integration suite ceiling is {SUITE_CEILING} lines (CONTRACT.md, Pillar V.4); these are \
         over it and are not allowlisted: {over:?}. Split the suite by domain, or move shared \
         fixtures into tests/common/mod.rs"
    );
}

#[test]
fn an_allowlisted_suite_may_not_grow() {
    let grown: Vec<String> = SUITE_ALLOWLIST
        .iter()
        .filter_map(|(name, cap)| {
            let lines = line_count(&repo_root().join(name));
            (lines > *cap).then(|| format!("{name} was {cap}, is now {lines}"))
        })
        .collect();
    assert!(
        grown.is_empty(),
        "an allowlisted suite may shrink but never grow: the recorded count is a cap and this ratchet \
         only tightens (CONTRACT.md, Pillar V.4). {grown:?}"
    );
}

#[test]
fn the_suite_allowlist_may_only_shrink() {
    let stale: Vec<String> = SUITE_ALLOWLIST
        .iter()
        .filter_map(|(name, cap)| {
            let path = repo_root().join(name);
            if !path.is_file() {
                return Some(format!("{name} no longer exists and is still allowlisted for {cap}"));
            }
            let lines = line_count(&path);
            (lines <= SUITE_CEILING)
                .then(|| format!("{name} is {lines}, inside the {SUITE_CEILING}-line ceiling, still allowlisted"))
        })
        .collect();
    assert!(
        stale.is_empty(),
        "the suite allowlist may only shrink; delete these entries in the commit that shrank them: \
         {stale:?}"
    );
}
