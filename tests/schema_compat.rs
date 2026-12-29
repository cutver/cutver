//! Version `1` of every JSON surface only grows (#346): no key inside it is removed, renamed or
//! re-typed.
//!
//! `src/cli/json.rs` pins the envelope and two toy payloads, and `tests/machine_error_contract.rs`
//! pins the failure half, but neither states the **key set** a consumer parses, so until now a
//! surface could lose a key and every test stayed green. This suite is that statement: one constant
//! per surface, derived from what the binary emits, naming the page or the struct that owns it.
//!
//! The assertion is `emitted ⊇ pinned`, never equality, because the rule is additive
//! (`docs/internals/machine-contract.md`): a new key is not a new version. What fails here is a key
//! that disappears or is renamed — a consumer that already reads it silently starts getting `null`,
//! which is the change that would require `schemaVersion` 2.
//!
//! Every spawn goes through `common::cutver_command`, the hermetic helper phase 4A added: it removes
//! `GITHUB_ACTIONS`, `GITHUB_OUTPUT` and `GITHUB_STEP_SUMMARY`, so a runner cannot switch the CI
//! channel on under a test that asserts the exact bytes of a surface.

mod common;

use std::collections::BTreeSet;

use common::*;
use serde_json::Value;

/// The first bytes of a compact surface: the version is the first key of the object, so a consumer
/// reads it before the payload it may not understand.
const COMPACT_PREFIX: &str = r#"{"schemaVersion":1,"#;

/// The first bytes of a pretty-printed surface. Same promise, same position, two leading spaces.
const PRETTY_PREFIX: &str = "{\n  \"schemaVersion\": 1,";

/// The keys `cutver plan --json` must carry, in the order it documents them.
///
/// Source of truth: `docs/internals/machine-contract-surfaces.md` § `cutver plan --json` (every key
/// is spelled there, in that order), owned by `ReleasePlan` (`crates/cutver-core/src/bump/plan.rs:62`), whose own doc
/// comment says the keys and their order are the contract. This is the richest surface: it carries
/// `read_only`, the version pair, the phases, the artifacts and the gates.
const PLAN_KEYS: [&str; 20] = [
    "read_only",
    "level",
    "current_version",
    "next_version",
    "tag",
    "floating_tag",
    "commit",
    "branch",
    "commit_message",
    "notes",
    "changelog",
    "manifests",
    "preflight",
    "phases",
    "artifacts",
    "gates",
    "blockers",
    "releasable",
    "tag_prefix",
    "notes_path",
];

/// The keys the release result carries on `cutver bump --json` and in `--report`.
///
/// Source of truth: `docs/reference/cli.md` under `cutver bump` (the field order is spelled out
/// there), owned by `SummaryJson` (`src/cli/runner/bump.rs`). The list is the same for a real and a
/// `--dry-run` run: only the values differ, so a dry run pins the keys without cutting a release.
///
/// The last three are the record `#324` T1 added of what the run applied. They are not the
/// authorization source — that is `release plan --json`, whose `notes` carries the rendered entry
/// (S4a) — so they name the same things the plan does (S4b): `manifests[]` as `{path, from, to}`,
/// `changelog_path` for the plan's `changelog.path`, and `commit_message`.
const BUMP_KEYS: [&str; 12] = [
    "released",
    "deferred",
    "version",
    "tag",
    "commit",
    "floating_tag",
    "publish_push_command",
    "publish_commands",
    "manifests",
    "changelog_path",
    "commit_message",
    "notes",
];

/// The keys `cutver publish --json` must carry, and the same keys a `--dry-run` reports.
///
/// Source of truth: `PublishJson` (`src/cli/runner/publish.rs:204`), whose field order is the
/// contract, together with the two objects it embeds: one `[publish] commands` result per entry
/// (`position`, `command`, `exit_code`) and the `on_post_release` outcome (`dispatched`,
/// `left_alone`). This is the closing phase's whole outcome, and a program that drives the release
/// tail from a subprocess has no other way to read it: the plan tree a human reads is prose, and the
/// exit code only says whether the run worked. A dry run reports the same nine keys with the values
/// of a rehearsal (S5), which is why the baseline is pinned without cutting a release.
const PUBLISH_KEYS: [&str; 9] = [
    "tag",
    "commit",
    "dry_run",
    "tag_skipped",
    "pushed_refs",
    "floating_tag",
    "floating_tag_moved",
    "publish_commands",
    "post_release",
];

/// The keys `cutver attest --json` must carry.
///
/// Source of truth: `AttestJson` (`src/cli/runner/dispatch.rs:245`), field order included. The object
/// is the record `attest` just wrote plus the file it landed in, so a wrapper learns which
/// attestation `publish --require-gate` will read without re-deriving `[gates] dir`; `run` is
/// present and `null` when the gate names none, so an adapter parses one shape instead of two.
const ATTEST_KEYS: [&str; 6] = ["gate", "commit", "conclusion", "verified_at", "run", "path"];

/// The keys `cutver init --json` must carry.
///
/// Source of truth: `InitJson` (`crates/cutver-core/src/init/scaffold/runner.rs:260`), field order included: the
/// manifests detected (each one a `path`, `is_root` and `kind`), the primary source of truth chosen
/// and the files the run wrote. A wrapper that loses `primary` has to guess which manifest is the
/// version's source of truth, and one that loses `files_written` cannot tell what it may now commit.
/// `dry_run` is what says whether those files exist: `init --dry-run` reports the plan in the same keys
/// and writes nothing (ADR-0006 rule 1), so the flag is the difference between a plan and a result.
const INIT_KEYS: [&str; 4] = ["manifests", "primary", "files_written", "dry_run"];

/// The keys `cutver doctor --json` must carry.
///
/// Source of truth: `docs/internals/machine-contract-surfaces.md` § `doctor --json` (the example
/// object and its bullets), owned by `DoctorReport` (`src/cli/doctor.rs:20`). Drift is data on
/// stdout with exit `2`, so these keys are the whole machine-readable outcome of the diagnosis.
/// `warnings` is the deprecation channel `CONTRACT.md` Pillar IV.2 names `doctor` for (#272): a
/// runner that reads the diagnosis has to be able to act on a rename without scraping stderr.
const DOCTOR_KEYS: [&str; 5] = ["ok", "checks", "version_drift", "changelog_drift", "warnings"];

/// The keys `cutver plugin list --json` must carry.
///
/// Source of truth: `docs/internals/machine-contract.md` § Surfaces (`{"schemaVersion", "plugins":
/// [...]}`) and `docs/reference/cli-tools.md`, owned by the `PluginListJson` struct in
/// `src/cli/runner/plugin.rs`. `plugins` stays an object key rather than a bare array so the version
/// has somewhere to live.
#[cfg(feature = "plugins")]
const PLUGIN_LIST_KEYS: [&str; 1] = ["plugins"];

/// The keys every object inside `plugin list --json`'s `plugins` array must carry.
///
/// Source of truth: `PluginStatus` (`crates/cutver-core/src/plugin/manage/status.rs:26`), whose field
/// order is the contract, read back from a live run by `tests/plugin_manage.rs:137`. Pinning only the
/// wrapper said nothing about what a consumer parsing one entry gets: `installed` and `digest` are
/// the two the human report is built from, and `source`/`declared_hash` are `null`-when-absent rather
/// than omitted, so one shape parses whether or not the artifact is in the cache.
#[cfg(feature = "plugins")]
const PLUGIN_LIST_ENTRY_KEYS: [&str; 6] = ["name", "runtime", "source", "declared_hash", "installed", "digest"];

/// The keys `cutver plugin info --json` must carry.
///
/// Source of truth: `RegistryEntryJson` (`crates/cutver-core/src/plugin/registry/info.rs:14`), which
/// the runner renders as `to_string_pretty(&Versioned::new(&entry))`
/// (`src/cli/runner/plugin/info.rs:17`). The command fetches the entry over https before it renders
/// anything, so this document is not observable from a binary run without the network — which a
/// hermetic suite does not touch (Pillar IV.1) — and the reproduction in this suite is that one
/// expression over the same public type, so a key removed from or renamed in the type fails here
/// exactly as it would there.
#[cfg(feature = "plugins")]
const PLUGIN_ENTRY_KEYS: [&str; 7] = [
    "name",
    "description",
    "author",
    "tier",
    "repository",
    "capabilities",
    "releases",
];

/// The keys every object inside a registry entry's `releases` array must carry.
///
/// Source of truth: `RegistryReleaseJson` (`crates/cutver-core/src/plugin/registry/info.rs:26`).
/// `version` and `sha256` are what `plugin add` installs against, so a consumer that resolves a
/// release from this surface reads them on a nested object the entry pin above does not reach.
#[cfg(feature = "plugins")]
const PLUGIN_RELEASE_KEYS: [&str; 3] = ["version", "url", "sha256"];

/// The keys `cutver plugin search --json` must carry.
///
/// Source of truth: the wrapper `SearchJson` (`src/cli/runner/plugin/search.rs:19`), rendered by
/// `render_search_json` as `to_string_pretty(&Versioned::new(&payload))` (`:23`). It is the same
/// wrapper `plugin list` uses and it is
/// kept as its own constant on purpose: each pin has to fail naming the surface it belongs to, and
/// the two commands evolve in different files. Every object inside the array is a
/// `RegistryEntryJson`, pinned by [`PLUGIN_ENTRY_KEYS`].
#[cfg(feature = "plugins")]
const PLUGIN_SEARCH_KEYS: [&str; 1] = ["plugins"];

/// An index base on a closed loopback port, for the surfaces that fetch before they render.
///
/// `search_plugins` skips an entry it cannot fetch, so the command still exits 0 and renders its
/// document with an empty list: the wrapper is observable without this suite ever reaching the
/// network or resolving a name.
#[cfg(feature = "plugins")]
const CLOSED_LOOPBACK_INDEX: &str = "https://127.0.0.1:1/";

/// `sha256("hello")`, so the fixtures carry a digest of the shape both surfaces promise without the
/// suite gaining a hashing dependency — the same value `tests/plugin_manage.rs:19` uses.
#[cfg(feature = "plugins")]
const PLUGIN_ARTIFACT_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

/// The keys the machine error envelope must carry.
///
/// Source of truth: `docs/internals/machine-contract.md` § Errors, owned by `FailureJson` /
/// `FailureBody` (`src/cli/machine.rs`). A consumer branches on `code`, reads the outcome from
/// `exitCode` and shows `message`; losing one leaves a CI job holding an object it cannot classify.
const ERROR_KEYS: [&str; 1] = ["error"];

/// The keys inside the envelope's `error` object.
const ERROR_BODY_KEYS: [&str; 3] = ["code", "exitCode", "message"];

/// A workspace all five success surfaces can describe: two manifests that agree, a changelog with
/// one released entry, the tag for it, and one `feat` commit after it, so `plan` has something to
/// release and `changelog latest` has a commit range it can read.
fn workspace(name: &str) -> FixtureGuard {
    assert!(
        git_available(),
        "the git CLI is required to build the surface fixtures but was not found in PATH"
    );
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#;
    let guard = FixtureGuard::new(name);
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.1.0] - 2026-01-01\n\n### Features\n- older work\n",
    );
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    fixture.write("after-release.txt", "work done after the tagged release\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    // #307: the release this fixture rehearses is a `minor`, so its range declares what it does
    // about compatibility — reviewed none, because a feature that is additive changes nothing.
    run_git_ok(
        &fixture.dir,
        &[
            "commit",
            "-m",
            "feat: work after the release",
            "-m",
            "NO-BREAKING-CHANGE: the feature is additive and no released contract changes",
            "-q",
        ],
    );
    guard
}

/// Runs the binary in `fixture` and returns its stdout, failing on a non-zero exit with the stderr
/// that explains it.
fn stdout_of_success(fixture: &Fixture, args: &[&str], surface: &str) -> String {
    let output = cutver_command(&fixture.dir)
        .args(args)
        .output()
        .expect("failed to execute the cutver binary");
    assert_eq!(
        output.status.code(),
        Some(0),
        "`{surface}` must succeed for its key set to be observable, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).to_string()
}

/// The full sha `git rev-parse` resolves for `revision`, failing with git's own stderr.
///
/// A surface that takes a commit needs a real one rather than the message the fixture helper
/// returns, and a wrong sha would make the surface under test report a refusal instead of an object.
fn git_sha(fixture: &Fixture, revision: &str, surface: &str) -> String {
    let output = run_git(&fixture.dir, &["rev-parse", revision]);
    assert!(
        output.status.success(),
        "`{surface}` needs the commit `{revision}` resolves to, and `git rev-parse` failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
    assert_eq!(
        sha.len(),
        40,
        "`{surface}` needs a full commit sha, and `{revision}` resolved to {sha:?}"
    );
    sha
}

/// The properties this suite exists for, asserted the same way on every surface: the version is `1`,
/// the object opens with it at the exact documented bytes, and no pinned key is gone.
fn assert_surface(surface: &str, document: &str, baseline: &[&str], prefix: &str) {
    assert!(
        document.starts_with(prefix),
        "{surface} must keep `schemaVersion` as its first key, at the bytes `{prefix}`: a consumer \
         that reads the version before the payload (and refuses a version it does not know) would \
         otherwise have to parse the whole object before it can decide. Got: {document:?}"
    );

    let parsed: Value = serde_json::from_str(document.trim())
        .unwrap_or_else(|err| panic!("{surface} must be one JSON object, got {document:?}: {err}"));

    assert_eq!(
        parsed["schemaVersion"], 1,
        "{surface} changed the schema version. Version 1 only grows additively; a change to `2` \
         breaks every consumer pinned to 1 and must come with a migration note in \
         docs/internals/machine-contract.md. Got: {document}"
    );

    let emitted = keys_of(&parsed, surface, document);
    assert_keeps_every_key(surface, &emitted, baseline);
}

/// The keys a surface emits, **exactly**, in the order its bytes carry them.
///
/// [`assert_surface`] states the additive rule (every pinned key is still there); this states the
/// whole set, which is what a plan a human authorizes needs: a key silently renamed or moved while
/// an unpinned one appeared would still satisfy the superset rule and still be a different document.
fn assert_exact_keys(surface: &str, document: &str, pinned: &[&str]) {
    let parsed: Value = serde_json::from_str(document.trim())
        .unwrap_or_else(|err| panic!("{surface} must be one JSON object, got {document:?}: {err}"));
    let emitted = keys_of(&parsed, surface, document);
    let expected: BTreeSet<String> = pinned.iter().map(|key| (*key).to_string()).collect();
    assert_eq!(
        emitted, expected,
        "{surface} must emit exactly {pinned:?}, in that order: a key that appeared unannounced, or \
         one that was renamed or dropped, changes the document a consumer already parses. Got: \
         {document}"
    );

    // `serde` emits a struct in declaration order, so the order is readable from the bytes and its
    // position is part of the contract (`docs/internals/machine-contract.md`).
    let mut cursor = 0;
    for key in pinned {
        let needle = format!("\"{key}\":");
        match document[cursor..].find(&needle) {
            Some(index) => cursor += index,
            None => panic!("{surface} must carry `{key}` after every key before it, got: {document}"),
        }
    }
}

/// The exact key set of the release result's *document*: the envelope's `schemaVersion` first, then
/// every key [`BUMP_KEYS`] pins. The plan tests compare against this rather than the payload alone, so
/// a key that appeared anywhere in the bytes fails the set.
fn bump_document_keys() -> Vec<&'static str> {
    let mut keys = vec!["schemaVersion"];
    keys.extend(BUMP_KEYS);
    keys
}

/// The keys of a parsed JSON object, failing with the document under test when it is not one.
fn keys_of(parsed: &Value, surface: &str, document: &str) -> BTreeSet<String> {
    parsed
        .as_object()
        .unwrap_or_else(|| panic!("{surface} must be a JSON object, got {document:?}"))
        .keys()
        .cloned()
        .collect()
}

/// The rule the whole suite exists for, over any object of a surface.
///
/// It takes the emitted key set rather than the document so the objects a surface *nests* — the entry
/// of `plugin list --json`, the release of a registry entry — are pinned by the same rule and the
/// same message as the document that carries them. A surface whose nested objects are unpinned is a
/// surface a consumer still cannot parse.
fn assert_keeps_every_key(surface: &str, emitted: &BTreeSet<String>, pinned: &[&str]) {
    let missing: Vec<&str> = pinned.iter().copied().filter(|key| !emitted.contains(*key)).collect();
    assert!(
        missing.is_empty(),
        "{surface} no longer emits {missing:?}. A consumer that already reads {} silently starts \
         getting `null` instead of a value, and nothing in the release failed to say so — removing \
         or renaming a key inside schema version 1 is a breaking change, so either keep the key or \
         bump the version and document the migration. Emitted keys: {emitted:?}",
        if missing.len() == 1 { "it" } else { "them" }
    );
}

/// The richest surface: `plan` carries `read_only`, the version pair, the phases, artifacts and
/// gates, and a machine that branches on any of them is the reason this baseline exists.
#[test]
fn plan_keeps_every_documented_key_in_schema_version_one() {
    let guard = workspace("schema-plan");
    let fixture = guard.fixture();

    let document = stdout_of_success(fixture, &["release", "plan", "--json"], "cutver plan --json");

    assert_surface("`cutver plan --json`", &document, &PLAN_KEYS, COMPACT_PREFIX);

    // The baseline above is only meaningful if the objects the pinned keys name are really there.
    let plan: Value = serde_json::from_str(document.trim()).expect("the plan is one JSON object");
    assert_eq!(
        plan["read_only"], true,
        "`read_only` is a property of the command, not of the invocation: a plan mutates nothing. \
         Got: {document}"
    );
    for (key, expected) in [("phases", 3), ("artifacts", 0), ("gates", 0)] {
        assert_eq!(
            plan[key].as_array().map(Vec::len),
            Some(expected),
            "`{key}` must still be the array the docs describe, or a consumer iterating it breaks. \
             Got: {document}"
        );
    }
    assert_eq!(plan["releasable"], true, "Got: {document}");
    assert_eq!(plan["tag_prefix"], "v", "Got: {document}");
    assert_eq!(plan["notes_path"], Value::Null, "Got: {document}");
}

#[test]
fn plan_reports_releasable_true_when_commits_exist_since_current_tag() {
    let guard = FixtureGuard::new("schema-plan-releasable-true");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#;
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.2.3] - 2026-01-01\n\n### Features\n- base\n",
    );
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.2.3"]);
    fixture.write("change.txt", "work after current tag\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-m", "fix: follow-up fix", "-q"]);

    let document = stdout_of_success(fixture, &["release", "plan", "--json"], "cutver plan --json");
    let plan: Value = serde_json::from_str(document.trim()).expect("the plan is one JSON object");
    assert_eq!(plan["releasable"], true, "Got: {document}");
}

#[test]
fn plan_reports_releasable_false_when_no_commits_exist_since_current_tag() {
    let guard = FixtureGuard::new("schema-plan-releasable-false");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#;
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.2.3] - 2026-01-01\n\n### Features\n- base\n",
    );
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.2.3"]);

    let document = stdout_of_success(
        fixture,
        &["release", "plan", "--json", "patch"],
        "cutver plan --json patch",
    );
    let plan: Value = serde_json::from_str(document.trim()).expect("the plan is one JSON object");
    assert_eq!(plan["next_version"], "1.2.4", "Got: {document}");
    assert_eq!(plan["releasable"], false, "Got: {document}");
}

#[test]
fn plan_reports_custom_tag_prefix_and_declared_notes_path() {
    let guard = FixtureGuard::new("schema-plan-custom-prefix-notes");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "pkg-v"
require_clean_tree = true

[release_notes]
"#;
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.1.0] - 2026-01-01\n\n### Features\n- base\n",
    );
    fixture.write("cutver.toml", cutver_toml);
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "pkg-v1.1.0"]);
    fixture.write("change.txt", "work after tag\n");
    run_git_ok(&fixture.dir, &["add", "-A"]);
    run_git_ok(&fixture.dir, &["commit", "-m", "fix: patch change", "-q"]);

    let document = stdout_of_success(fixture, &["release", "plan", "--json"], "cutver plan --json");
    let plan: Value = serde_json::from_str(document.trim()).expect("the plan is one JSON object");
    assert_eq!(plan["tag_prefix"], "pkg-v", "Got: {document}");
    assert_eq!(plan["tag"], "pkg-v1.2.4", "Got: {document}");
    assert_eq!(plan["notes_path"], ".github/releases/pkg-v1.2.4.md", "Got: {document}");
    assert_eq!(plan["releasable"], true, "Got: {document}");

    // Custom [release_notes] dir
    fixture.write("cutver.toml", &format!("{cutver_toml}dir = \"docs/releases\"\n"));
    run_git_ok(&fixture.dir, &["add", "cutver.toml"]);
    run_git_ok(&fixture.dir, &["commit", "-m", "chore: custom notes dir", "-q"]);

    let custom_doc = stdout_of_success(fixture, &["release", "plan", "--json"], "cutver plan --json");
    let custom_plan: Value = serde_json::from_str(custom_doc.trim()).expect("the plan is one JSON object");
    assert_eq!(
        custom_plan["notes_path"], "docs/releases/pkg-v1.2.4.md",
        "Got: {custom_doc}"
    );
}

/// The release result: `--dry-run` reports the same nine keys a real run does, so the key set is
/// pinned without cutting a release in the test.
#[test]
fn bump_dry_run_keeps_every_documented_key_in_schema_version_one() {
    let guard = workspace("schema-bump");
    let fixture = guard.fixture();

    let document = stdout_of_success(
        fixture,
        &["release", "bump", "--json", "--dry-run"],
        "cutver bump --json --dry-run",
    );

    assert_surface("`cutver bump --json --dry-run`", &document, &BUMP_KEYS, COMPACT_PREFIX);

    let result: Value = serde_json::from_str(document.trim()).expect("the release result is one JSON object");
    assert_eq!(
        result["released"], false,
        "a dry run must keep reporting `released: false`, so a CI job reading it never claims a \
         release it did not cut. Got: {document}"
    );
}

/// The record the release carries, asserted through the CLI a consumer drives: the manifests with the
/// versions the run read and the one it would write, the changelog it prepends to, and the commit
/// message it would use (#324 T1, P1). `--report` is checked in the same run, because the flag is
/// documented to write *that same object* and the record is part of it.
#[test]
fn a_bump_dry_run_carries_the_record_it_would_apply() {
    let guard = workspace("schema-bump-plan");
    let fixture = guard.fixture();
    let report = fixture.dir.join("release.json");

    let document = stdout_of_success(
        fixture,
        &[
            "release",
            "bump",
            "--json",
            "--dry-run",
            "--report",
            report.to_str().expect("a UTF-8 report path"),
        ],
        "cutver bump --json --dry-run",
    );

    assert_surface("`cutver bump --json --dry-run`", &document, &BUMP_KEYS, COMPACT_PREFIX);
    assert_exact_keys("`cutver bump --json --dry-run`", &document, &bump_document_keys());

    let result: Value = serde_json::from_str(document.trim()).expect("the release result is one JSON object");
    assert_eq!(
        result["manifests"],
        serde_json::json!([
            {"path": "package.json", "from": "1.2.3", "to": "1.3.0"},
            {"path": "Cargo.toml", "from": "1.2.3", "to": "1.3.0"},
        ]),
        "the record names every manifest the run would rewrite, with the version it read and the one \
         it would write, under the names `plan --json` uses. Got: {document}"
    );
    assert_eq!(
        result["changelog_path"], "CHANGELOG.md",
        "the record names the changelog the run prepends to, relative to the workspace root, never an \
         absolute path a consumer outside the checkout cannot resolve. Got: {document}"
    );
    assert_eq!(
        result["commit_message"], "chore(release): v1.3.0",
        "the record carries the commit message the release commit would use. Got: {document}"
    );

    // The report file is the same document, record included: `--report` is documented as such and a
    // consumer reading the file instead of stdout must not get a smaller object.
    let written = std::fs::read_to_string(&report).expect("`--report` wrote the object");
    assert_eq!(
        written.trim_end(),
        document.trim(),
        "`--report` must write the object `--json` prints, plan and all"
    );
}

/// A real run reports the same keys with the values it applied, so an adapter parses one shape
/// whether the release it just performed was a rehearsal or not (#324 T1).
#[test]
fn a_real_bump_carries_the_same_record_keys() {
    let guard = workspace("schema-bump-plan-real");
    let fixture = guard.fixture();

    // The result is the *last* line of stdout, not the only one: the release commit's own git output
    // prints above it, exactly as the module contract says.
    let stdout = stdout_of_success(fixture, &["release", "bump", "--json"], "cutver bump --json");
    let document = stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .expect("`cutver bump --json` writes the object as its last line")
        .to_string();

    assert_surface("`cutver bump --json`", &document, &BUMP_KEYS, COMPACT_PREFIX);
    assert_exact_keys("`cutver bump --json`", &document, &bump_document_keys());

    let result: Value = serde_json::from_str(document.trim()).expect("the release result is one JSON object");
    assert_eq!(
        result["released"], true,
        "this fixture cuts a release, so the object reports one: {document}"
    );
    assert_eq!(
        result["manifests"],
        serde_json::json!([
            {"path": "package.json", "from": "1.2.3", "to": "1.3.0"},
            {"path": "Cargo.toml", "from": "1.2.3", "to": "1.3.0"},
        ]),
        "the plan a real run reports is the plan it applied, not a second reading of the tree: \
         {document}"
    );
    assert_eq!(result["changelog_path"], "CHANGELOG.md", "{document}");
    assert_eq!(result["commit_message"], "chore(release): v1.3.0", "{document}");
}

/// S4b: the two documents name the same things the same way, so a consumer diffs `plan --json` against
/// `bump --json` without a mapping table.
///
/// The authorization source stays the plan (S4a): this states that the shapes agree, not that `bump`
/// carries enough to authorize a release, which it deliberately does not — the rendered entry lives in
/// the plan's `notes` alone.
#[test]
fn the_release_record_names_the_plan_s_entries_the_same_way() {
    let guard = workspace("schema-bump-plan-parity");
    let fixture = guard.fixture();

    let plan_document = stdout_of_success(fixture, &["release", "plan", "--json"], "cutver release plan --json");
    let plan: Value = serde_json::from_str(plan_document.trim()).expect("the plan is one JSON object");
    let record_document = stdout_of_success(
        fixture,
        &["release", "bump", "--json", "--dry-run"],
        "cutver bump --json --dry-run",
    );
    let record: Value = serde_json::from_str(record_document.trim()).expect("the release result is one JSON object");

    assert_eq!(
        plan["read_only"], true,
        "the document a human authorizes is the plan, and it declares itself read-only: {plan_document}"
    );
    assert_eq!(
        record["manifests"], plan["manifests"],
        "the record and the plan must describe the same manifests under the same names, or a consumer \
         comparing them needs a mapping table. Plan: {plan_document}. Record: {record_document}"
    );
    assert_eq!(
        record["changelog_path"], plan["changelog"]["path"],
        "`changelog_path` is the plan's `changelog.path` and nothing else: {plan_document}"
    );
    assert_eq!(
        record["commit_message"], plan["commit_message"],
        "a dry run reports the commit message the plan says it would use: {plan_document}"
    );
    assert_eq!(
        record["version"], plan["next_version"],
        "the version the record reports is the one the plan promised: {plan_document}"
    );
}

/// The closing phase: a dry run reports the same nine keys a real run does, so the key set is pinned
/// without pushing a tag or driving `[publish] commands`. The tag is the version the fixture's
/// manifests declare, which `publish` refuses to publish under any other name; a rehearsal writes
/// nothing, so reporting it is enough.
#[test]
fn publish_dry_run_keeps_every_documented_key_in_schema_version_one() {
    let guard = workspace("schema-publish");
    let fixture = guard.fixture();

    let document = stdout_of_success(
        fixture,
        &["release", "publish", "--tag", "v1.2.3", "--dry-run", "--json"],
        "cutver publish --dry-run --json",
    );

    assert_surface(
        "`cutver publish --json --dry-run`",
        &document,
        &PUBLISH_KEYS,
        COMPACT_PREFIX,
    );

    let result: Value = serde_json::from_str(document.trim()).expect("the publish result is one JSON object");
    assert_eq!(
        result["dry_run"], true,
        "a dry run must keep saying it was one, so a wrapper never reports a rehearsal as a \
         release. Got: {document}"
    );
}

/// The attestation: the record just written and the path it landed in. `--json` reads no repository,
/// so the commit is the fixture's own HEAD, resolved rather than invented.
#[test]
fn attest_keeps_every_documented_key_in_schema_version_one() {
    let guard = workspace("schema-attest");
    let fixture = guard.fixture();
    let sha = git_sha(fixture, "HEAD", "cutver attest --json");

    let document = stdout_of_success(
        fixture,
        &[
            "gate",
            "attest",
            "ci",
            "--commit",
            &sha,
            "--conclusion",
            "success",
            "--json",
        ],
        "cutver attest --json",
    );

    assert_surface("`cutver attest --json`", &document, &ATTEST_KEYS, COMPACT_PREFIX);

    let record: Value = serde_json::from_str(document.trim()).expect("the attestation result is one JSON object");
    assert_eq!(
        record["conclusion"], "success",
        "the object reports the verdict that was recorded, not a default. Got: {document}"
    );
}

/// The scaffold: a fresh directory holding one manifest, so `init` has something to detect and a
/// configuration to write, and the object names both.
#[test]
fn init_keeps_every_documented_key_in_schema_version_one() {
    let guard = FixtureGuard::new("schema-init");
    let fixture = guard.fixture();
    // `package.json` is the one manifest `init` can configure on its own, so the key set is
    // observable without a `cutver.toml` already existing.
    fixture.write("package.json", PACKAGE_JSON);

    let document = stdout_of_success(fixture, &["config", "init", "--json"], "cutver init --json");

    assert_surface("`cutver init --json`", &document, &INIT_KEYS, COMPACT_PREFIX);

    let scaffold: Value = serde_json::from_str(document.trim()).expect("the init result is one JSON object");
    assert!(
        scaffold["manifests"].is_array(),
        "`manifests` stays the list a consumer iterates, never a bare array standing in for the \
         whole document. Got: {document}"
    );
}

/// The refusal half of the same surfaces: a `--json` invocation that is refused still writes the
/// exact empty string on stdout, so a consumer never parses half a document, and the envelope on
/// stderr keeps the class and the process code.
#[test]
fn a_refused_publish_keeps_stdout_empty_and_the_envelope_whole() {
    let guard = workspace("schema-publish-refusal");
    let fixture = guard.fixture();
    // A commit that is not HEAD: `publish` refuses it before the tag, the pushes and the commands.
    let behind = git_sha(fixture, "HEAD^", "the publish refusal");

    let output = cutver_command(&fixture.dir)
        .args(["release", "publish", "--tag", "v1.2.3", "--commit", &behind, "--json"])
        .output()
        .expect("failed to execute the cutver binary");

    assert_eq!(
        output.status.code(),
        Some(1),
        "a refusal exits 1 so the failure is observable, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "",
        "a refused `--json` invocation writes the exact empty string on stdout — not a blank line, \
         not the keys it had already rendered — because a consumer that reads stdout would \
         otherwise parse an empty document as a result"
    );
    let envelope = String::from_utf8_lossy(&output.stderr).to_string();

    assert_surface("the publish failure envelope", &envelope, &ERROR_KEYS, COMPACT_PREFIX);

    let parsed: Value = serde_json::from_str(envelope.trim()).expect("stderr is the failure envelope");
    let body = parsed["error"]
        .as_object()
        .unwrap_or_else(|| panic!("the envelope's `error` is an object, got {envelope:?}"));
    let body_keys: BTreeSet<&str> = body.keys().map(String::as_str).collect();
    let missing: Vec<&str> = ERROR_BODY_KEYS
        .iter()
        .copied()
        .filter(|key| !body_keys.contains(key))
        .collect();
    assert!(
        missing.is_empty(),
        "a refused publish keeps the envelope's `error` keys {missing:?}: the class lives in `code`, \
         never in the exit code, and the outcome in `exitCode`. Emitted keys: {body_keys:?}"
    );
    assert_eq!(
        parsed["error"]["code"], "publish",
        "the failure class is the command's, spelled in the envelope: {envelope}"
    );
    assert_eq!(
        parsed["error"]["exitCode"], 1,
        "`exitCode` must equal the process code, or the object and the status disagree: {envelope}"
    );
}

/// The release context a CI job renders release notes from. This is the prettiest surface and the
/// one with the widest key set, so a template reading a field must keep finding it.
#[test]
fn changelog_latest_keeps_every_release_context_key_in_schema_version_one() {
    let guard = workspace("schema-changelog");
    let fixture = guard.fixture();

    let document = stdout_of_success(
        fixture,
        &["changelog", "latest", "--json"],
        "cutver changelog latest --json",
    );

    assert_surface(
        "`cutver changelog latest --json`",
        &document,
        &CHANGELOG_CONTEXT_KEYS,
        PRETTY_PREFIX,
    );

    // `schemaVersion` is the contract version and `version` the release version: a consumer that
    // reads the wrong one gets a plausible number, so the split is pinned on the real surface too.
    let context: Value = serde_json::from_str(document.trim()).expect("the release context is one JSON object");
    assert_eq!(
        context["version"], "1.1.0",
        "`version` is the release the entry describes, never the schema version. Got: {document}"
    );
}

/// The release context of the release `show` was asked for, which is the *same* object `latest`
/// renders: `changelog show` and `changelog latest` differ in which entry they resolve, not in what
/// they serialize, so the key set is [`CHANGELOG_CONTEXT_KEYS`] and no second copy of it is kept —
/// two constants with the same 36 strings would drift, and a template that breaks on one breaks on
/// both.
///
/// The fixture carries two tagged releases because `--json` fails closed when the commit range is
/// unreadable, and the range of the release being shown is its previous tag to its own.
#[test]
fn changelog_show_keeps_every_release_context_key_in_schema_version_one() {
    let guard = FixtureGuard::new("schema-changelog-show");
    let fixture = guard.fixture();
    let cutver_toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"

[git]
tag_prefix = "v"
"#;
    fixture.write("cutver.toml", cutver_toml);
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write(
        "CHANGELOG.md",
        "# Changelog\n\n## [1.2.0] - 2026-02-01\n\n### Features\n- newer work\n\n## [1.1.0] - 2026-01-01\n\n### Fixes\n- older work\n",
    );
    init_git_repo(fixture);
    initial_commit(fixture);
    run_git_ok(&fixture.dir, &["tag", "v1.1.0"]);
    run_git_ok(
        &fixture.dir,
        &["commit", "--allow-empty", "-q", "-m", "feat: newer work"],
    );
    run_git_ok(&fixture.dir, &["tag", "v1.2.0"]);

    let document = stdout_of_success(
        fixture,
        &["changelog", "show", "1.2.0", "--json"],
        "cutver changelog show --json",
    );

    assert_surface(
        "`cutver changelog show --json`",
        &document,
        &CHANGELOG_CONTEXT_KEYS,
        PRETTY_PREFIX,
    );

    // The release it was *asked for*, not the newest one in the file: a consumer that renders the
    // wrong entry still gets a plausible object, so the two ends are pinned on the real surface.
    let context: Value = serde_json::from_str(document.trim()).expect("the release context is one JSON object");
    assert_eq!(
        context["version"], "1.2.0",
        "`show` describes the release it was asked for, never the newest entry. Got: {document}"
    );
    assert_eq!(
        context["previous_version"], "1.1.0",
        "`show` reads the range from the previous tag, and reports it. Got: {document}"
    );
}

/// The diagnosis. Drift is data on stdout with exit `2`, so these keys are the entire machine
/// surface of `doctor`.
#[test]
fn doctor_keeps_every_documented_key_in_schema_version_one() {
    let guard = workspace("schema-doctor");
    let fixture = guard.fixture();

    let document = stdout_of_success(fixture, &["doctor", "--json"], "cutver doctor --json");

    assert_surface("`cutver doctor --json`", &document, &DOCTOR_KEYS, PRETTY_PREFIX);
}

/// The plugin list, which wraps its entries in an object so the version has somewhere to live. A
/// lean binary does not build the subcommand at all, so the test only exists with the feature.
#[cfg(feature = "plugins")]
#[test]
fn plugin_list_keeps_its_plugins_key_in_schema_version_one() {
    let guard = workspace("schema-plugin-list");
    let fixture = guard.fixture();
    // The plugin cache is resolved from the environment; keep it inside the fixture so the test
    // never reads or writes the ambient cache of whoever runs it.
    let cache = fixture.dir.join("plugin-cache");
    // One configured plugin, because the keys *inside* the array are only observable when the array
    // has an entry: an empty list pins the wrapper and nothing it carries. The artifact is left out
    // of the cache on purpose, so this is the `installed: false` / `digest: "unknown"` shape — the
    // one where a consumer would otherwise hit a `null` it did not expect.
    fixture.write(
        "cutver.toml",
        &format!(
            "{}\n[plugins.demo]\nruntime = \"wasm\"\nsource = \"demo-0.1.0.wasm\"\nhash = \"{PLUGIN_ARTIFACT_SHA256}\"\n",
            fixture.read("cutver.toml")
        ),
    );

    let output = cutver_command(&fixture.dir)
        .env("CUTVER_PLUGIN_CACHE_DIR", &cache)
        .args(["plugin", "list", "--json"])
        .output()
        .expect("failed to execute the cutver binary");
    assert_eq!(
        output.status.code(),
        Some(0),
        "`cutver plugin list --json` must succeed for its key set to be observable, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document = String::from_utf8_lossy(&output.stdout).to_string();

    assert_surface(
        "`cutver plugin list --json`",
        &document,
        &PLUGIN_LIST_KEYS,
        PRETTY_PREFIX,
    );

    let list: Value = serde_json::from_str(document.trim()).expect("the plugin list is one JSON object");
    let plugins = list["plugins"].as_array().unwrap_or_else(|| {
        panic!(
            "`plugins` stays the array a consumer iterates, never a bare array standing in for the \
             whole document. Got: {document}"
        )
    });
    let entry = plugins.first().unwrap_or_else(|| {
        panic!("the fixture configures one plugin, so the list has one entry to pin the keys inside it: {document}")
    });
    assert_keeps_every_key(
        "`cutver plugin list --json`'s entry",
        &keys_of(entry, "`cutver plugin list --json`'s entry", &document),
        &PLUGIN_LIST_ENTRY_KEYS,
    );
}

/// The registry entry `plugin info` prints, reproduced from the type the runner serializes.
///
/// The command fetches over https first, so no hermetic fixture can make it print this document; one
/// expression in `src/cli/runner/plugin/info.rs` does, and this is that expression over the same
/// public type and the same envelope.
#[cfg(feature = "plugins")]
fn plugin_entry_document() -> String {
    use cutver::contract::Versioned;
    use cutver::plugin::registry::{RegistryEntryJson, RegistryReleaseJson};

    let entry = RegistryEntryJson {
        name: "github-publish",
        description: "Publish a GitHub release",
        author: "cutver",
        tier: "official",
        repository: "https://github.com/cutver/plugins",
        capabilities: vec!["on_post_release"],
        releases: vec![RegistryReleaseJson {
            version: "0.2.1".to_string(),
            url: "https://example.invalid/github-publish-0.2.1.wasm",
            sha256: PLUGIN_ARTIFACT_SHA256,
        }],
    };
    serde_json::to_string_pretty(&Versioned::new(&entry)).expect("the registry entry serializes")
}

/// The entry `plugin info` describes, which a wrapper reads to decide what it may install.
#[cfg(feature = "plugins")]
#[test]
fn plugin_info_keeps_every_entry_key_in_schema_version_one() {
    let document = plugin_entry_document();

    assert_surface(
        "`cutver plugin info --json`",
        &document,
        &PLUGIN_ENTRY_KEYS,
        PRETTY_PREFIX,
    );

    let entry: Value = serde_json::from_str(document.trim()).expect("the registry entry is one JSON object");
    let release = entry["releases"][0]
        .as_object()
        .unwrap_or_else(|| panic!("`releases` stays the array of objects a consumer resolves against: {document}"));
    assert_keeps_every_key(
        "`cutver plugin info --json`'s release",
        &keys_of(
            &Value::Object(release.clone()),
            "`cutver plugin info --json`'s release",
            &document,
        ),
        &PLUGIN_RELEASE_KEYS,
    );
}

/// The search result: the wrapper the runner owns (`SearchJson`, private to it), over registry
/// entries.
///
/// The command fetches every entry over https, but `search_plugins` skips an entry it cannot fetch,
/// so an index base on a closed loopback port still renders the document — empty list, exit 0, no
/// DNS and no egress. What that run cannot show is the objects inside the array, which are the
/// `RegistryEntryJson` [`PLUGIN_ENTRY_KEYS`] pins above.
#[cfg(feature = "plugins")]
#[test]
fn plugin_search_keeps_its_plugins_key_in_schema_version_one() {
    let guard = FixtureGuard::new("schema-plugin-search");
    let fixture = guard.fixture();

    let document = stdout_of_success(
        fixture,
        &["plugin", "search", "--json", "--registry", CLOSED_LOOPBACK_INDEX],
        "cutver plugin search --json",
    );

    assert_surface(
        "`cutver plugin search --json`",
        &document,
        &PLUGIN_SEARCH_KEYS,
        PRETTY_PREFIX,
    );

    let result: Value = serde_json::from_str(document.trim()).expect("the search result is one JSON object");
    assert!(
        result["plugins"].is_array(),
        "`plugins` stays the array a consumer iterates, never a bare array standing in for the whole \
         document. Got: {document}"
    );
}

/// The failure half: a command that asked for machine output reports its failure as one object on
/// stderr, and that object keeps the three keys a consumer branches on.
#[test]
fn the_error_envelope_keeps_every_documented_key_in_schema_version_one() {
    // An empty workspace: no `cutver.toml` anywhere, so `bump --json` fails before it does anything.
    let guard = FixtureGuard::new("schema-error");
    let fixture = guard.fixture();

    let output = cutver_command(&fixture.dir)
        .args(["release", "bump", "--json"])
        .output()
        .expect("failed to execute the cutver binary");
    assert_eq!(
        output.status.code(),
        Some(1),
        "the failure needs a machine channel to be observable, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.is_empty(),
        "a failure prints the envelope on stderr and nothing on stdout, or a consumer reads half a \
         document: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let envelope = String::from_utf8_lossy(&output.stderr).to_string();

    assert_surface("the machine error envelope", &envelope, &ERROR_KEYS, COMPACT_PREFIX);

    let parsed: Value = serde_json::from_str(envelope.trim()).expect("stderr is the failure envelope");
    let body = parsed["error"]
        .as_object()
        .unwrap_or_else(|| panic!("the envelope's `error` is an object, got {envelope:?}"));
    let body_keys: BTreeSet<&str> = body.keys().map(String::as_str).collect();
    let missing: Vec<&str> = ERROR_BODY_KEYS
        .iter()
        .copied()
        .filter(|key| !body_keys.contains(key))
        .collect();
    assert!(
        missing.is_empty(),
        "the envelope's `error` no longer carries {missing:?}: a consumer branches on `code`, reads \
         the outcome from `exitCode` and shows `message`, so losing one leaves a CI job with an \
         object it cannot classify. Emitted keys: {body_keys:?}"
    );
    assert_eq!(
        parsed["error"]["exitCode"],
        output.status.code().unwrap(),
        "`exitCode` must equal the process exit code, or the object and the status disagree: \
         {envelope}"
    );
}
