//! The `cutver.toml` that `cutver init` writes: the smaller default scaffold of ADR-0006 rule 1.
//!
//! The generated file is the first thing a project reads, so the tables it does **not** write are as
//! much of a promise as the tables it does: a scaffold that emits `[preflight]`, `[hooks]` and
//! `[publish]` hands a first project gates, plugins and channels it never asked for (ADR-0006's
//! rejected alternative (c)). This suite holds the file to the shape rule 1 decides — the detected
//! `[[manifest]]` entries, `[changelog]` and `[git]` — parses it with a TOML reader instead of
//! grepping it, and then does what a reader does next: loads it, runs `cutver doctor` on it, and
//! checks that the loader still takes its version from the first declared manifest with no
//! `[version] current_source` to point at one.
//!
//! Cross-platform on purpose. The shape of the generated file used to be pinned only in
//! `crates/cutver-core/src/init/scaffold/tests.rs` and `tests/e2e_init.rs`, and the second is `#![cfg(unix)]`: nothing
//! executed the contract on a Windows host. This file spawns the real binary, so it runs everywhere.

mod common;

use std::collections::BTreeSet;

use common::{CARGO_TOML, Fixture, FixtureGuard, PACKAGE_JSON, cutver_command};
use toml::Value;

/// The tables the scaffold writes for a Rust project, in the order it writes them: the detected
/// manifests, the changelog, the release guards of `[git]`, and the hook those guards need
/// (ADR-0006 rule 1, and the lockfile reason the generator states).
const SCAFFOLD_TABLES: [&str; 4] = ["manifest", "changelog", "git", "hooks"];

/// The tables the maximal scaffold used to write and the smaller one must not, not even as a
/// commented line: a commented catalogue is a paragraph to transcribe, and the path to those tables is
/// a subcommand or a page (ADR-0006 rule 1).
const REMOVED_TABLES: [&str; 4] = ["preflight", "project", "publish", "version"];

/// `cutver` in `dir` with the CI channel's variables removed by [`cutver_command`], so a summary is
/// compared as plain bytes whatever the runner exports.
fn cutver(fixture: &Fixture, args: &[&str]) -> std::process::Output {
    cutver_command(&fixture.dir)
        .args(args)
        .output()
        .expect("failed to execute the cutver binary")
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

/// Runs `cutver init` and answers the generated document twice: as the bytes on disk, and as the
/// TOML those bytes parse to. The parse is the point — a key or a table is a shape a reader does not
/// see in a substring match.
fn scaffold(fixture: &Fixture) -> (String, Value) {
    let out = cutver(fixture, &["config", "init"]);
    assert_eq!(out.status.code(), Some(0), "`cutver init` failed:\n{}", stderr_of(&out));

    let text = fixture.read("cutver.toml");
    let parsed: Value =
        toml::from_str(&text).unwrap_or_else(|err| panic!("the generated file is not TOML: {err}\n{text}"));
    (text, parsed)
}

/// The top-level keys of a parsed document, sorted, so two files can be compared by shape.
fn tables(parsed: &Value) -> BTreeSet<String> {
    parsed
        .as_table()
        .unwrap_or_else(|| panic!("the generated file is a TOML document, got {parsed:?}"))
        .keys()
        .cloned()
        .collect()
}

/// Every line that opens a table, commented or not, reduced to the table's name: `# [preflight]` and
/// `[preflight]` both answer `preflight`, and `[[manifest]]` answers `manifest`.
///
/// This is how "not even as a commented line" is checked: a catalogue that survives as a comment is
/// still a table the scaffold teaches, and a reader who uncomments it gets a file this change was
/// written to stop emitting.
fn table_headers(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim_start().trim_start_matches('#').trim_start())
        .filter(|line| line.starts_with('['))
        .map(|line| {
            line.trim_matches(|c| c == '[' || c == ']')
                .split('.')
                .next()
                .unwrap_or_default()
                .trim()
                .to_string()
        })
        .collect()
}

/// The shape of the document: every table header in order, each name once. Two projects with a
/// different number of manifests have the same shape when the tables after them are the same.
fn table_shape(text: &str) -> Vec<String> {
    let mut shape: Vec<String> = Vec::new();
    for header in table_headers(text) {
        if !shape.contains(&header) {
            shape.push(header);
        }
    }
    shape
}

/// One spelling for a path the two sides name differently: `load` resolves `current_source` against
/// the workspace root, so comparing it to the spelling the document declares would fail on a host
/// whose temp directory has a second name (`/var` through `/private/var` on macOS).
fn resolved(path: impl AsRef<std::path::Path>) -> std::path::PathBuf {
    let path = path.as_ref();
    std::fs::canonicalize(path).unwrap_or_else(|err| panic!("the path must exist, {} failed: {err}", path.display()))
}

/// Nothing the maximal file wrote comes back, in any spelling: a table, or a line that opens it with
/// a `#` in front.
fn assert_no_removed_table(text: &str) {
    let headers = table_headers(text);
    for removed in REMOVED_TABLES {
        assert!(
            !headers.iter().any(|header| header == removed),
            "`[{removed}]` is not part of the smaller scaffold, and a commented catalogue of it is \
             still the paragraph rule 1 removes:\n{text}"
        );
    }
}

fn manifest_paths(parsed: &Value) -> Vec<String> {
    parsed["manifest"]
        .as_array()
        .unwrap_or_else(|| panic!("`[[manifest]]` is an array of tables, got {parsed:?}"))
        .iter()
        .map(|entry| {
            entry["path"]
                .as_str()
                .unwrap_or_else(|| panic!("every manifest declares a path, got {entry:?}"))
                .to_string()
        })
        .collect()
}

/// S1 of ADR-0006 rule 1: the file a first project is handed holds the detected manifests, the
/// changelog, the git release guards and the one hook those guards need, and stops there.
#[test]
fn init_writes_only_the_tables_a_first_release_needs() {
    let guard = FixtureGuard::new("init-minimal-rust");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);

    let (text, parsed) = scaffold(fixture);

    let found = tables(&parsed);
    let expected: BTreeSet<String> = SCAFFOLD_TABLES.iter().map(|table| table.to_string()).collect();
    assert_eq!(
        found, expected,
        "the scaffold writes the detected manifests, `[changelog]`, `[git]` and the `[hooks]` block \
         the Rust guard needs, and no other table:\n{text}"
    );

    // The order is part of the shape: manifests first, so the source of truth is readable before
    // anything that qualifies it.
    assert_eq!(
        table_headers(&text),
        SCAFFOLD_TABLES.to_vec(),
        "the generated file declares its tables in this order:\n{text}"
    );

    // The detection still reaches the file, in the only spelling the loader reads.
    assert_eq!(manifest_paths(&parsed), vec!["Cargo.toml".to_string()], "{text}");
    assert_eq!(parsed["manifest"][0]["kind"].as_str(), Some("cargo-package"), "{text}");

    // And the tables that stay still carry what a first release reads.
    assert_eq!(parsed["changelog"]["path"].as_str(), Some("CHANGELOG.md"), "{text}");
    assert_eq!(
        parsed["changelog"]["template_file"].as_str(),
        Some(".github/templates/cutver/RELEASE.md"),
        "the scaffolded template is the one the changelog reads:\n{text}"
    );
    assert_eq!(parsed["git"]["require_branch"].as_str(), Some("main"), "{text}");
    assert_eq!(parsed["git"]["require_clean_tree"].as_bool(), Some(true), "{text}");
    assert_eq!(
        parsed["git"]["commit_message"].as_str(),
        Some("chore(release): v{version} [skip ci]"),
        "the release commit still tells CI to skip itself:\n{text}"
    );

    // `post_bump` is the other half of `require_clean_tree`: the lockfile records the package
    // version, so a bump without it leaves the tree dirty behind its own release commit.
    assert_eq!(
        parsed["hooks"]["post_bump"].as_str(),
        Some("cargo check --workspace"),
        "a Rust project gets the hook that refreshes its lockfile:\n{text}"
    );
    assert!(
        parsed["hooks"].get("default_timeout").is_none(),
        "a bound on the hook is the project's choice, not the scaffold's:\n{text}"
    );

    assert_no_removed_table(&text);
}

/// The scaffold reads the manifests, not the ecosystem, but the two ecosystems are not the same
/// problem: `Cargo.lock` records the package version, so a Rust project gets the hook that keeps the
/// lockfile and the clean-tree guard compatible, and a project with no Rust hint gets no `[hooks]` at
/// all — cutver cannot name another ecosystem's lockfile command honestly.
#[test]
fn only_a_rust_project_gets_the_post_bump_hook() {
    let node_only = FixtureGuard::new("init-minimal-node-only");
    node_only.fixture().write("package.json", PACKAGE_JSON);
    let (node_text, node_parsed) = scaffold(node_only.fixture());

    assert_eq!(
        tables(&node_parsed),
        ["changelog", "git", "manifest"].map(String::from).into_iter().collect(),
        "a project with no Rust hint gets the three tables and no hook:\n{node_text}"
    );
    assert_no_removed_table(&node_text);

    let rust = FixtureGuard::new("init-minimal-rust-only");
    rust.fixture().write("Cargo.toml", CARGO_TOML);
    let (rust_text, rust_parsed) = scaffold(rust.fixture());
    assert_no_removed_table(&rust_text);
    assert_eq!(
        rust_parsed["hooks"]["post_bump"].as_str(),
        Some("cargo check --workspace"),
        "a Rust project gets the hook that keeps its lockfile and its clean-tree guard compatible:\n{rust_text}"
    );

    // A Rust project differs from the Node one by `[hooks]` and by nothing else.
    assert_eq!(
        table_shape(&rust_text)
            .into_iter()
            .filter(|table| table != "hooks")
            .collect::<Vec<String>>(),
        table_shape(&node_text),
        "the two ecosystems get the same document apart from the hook:\n{rust_text}\n---\n{node_text}"
    );
    assert_eq!(rust_parsed["changelog"], node_parsed["changelog"], "{rust_text}");
    assert_eq!(rust_parsed["git"], node_parsed["git"], "{rust_text}");

    // And the Node *hint* changes nothing when Rust is already there: the same Rust project with a
    // `package.json` beside its `Cargo.toml` is the shape above, hooks included.
    let rust_and_node = FixtureGuard::new("init-minimal-rust-and-node");
    rust_and_node.fixture().write("Cargo.toml", CARGO_TOML);
    rust_and_node.fixture().write("package.json", PACKAGE_JSON);
    let (mixed_text, mixed_parsed) = scaffold(rust_and_node.fixture());

    assert_eq!(
        table_shape(&mixed_text),
        table_shape(&rust_text),
        "a `package.json` beside a `Cargo.toml` adds no table and removes none:\n{mixed_text}"
    );
    assert_eq!(tables(&mixed_parsed), tables(&rust_parsed), "{mixed_text}");
    assert_eq!(
        manifest_paths(&mixed_parsed).len(),
        2,
        "the probe is a real polyglot project, so both manifests reach the file:\n{mixed_text}"
    );
    assert!(
        !table_headers(&mixed_text).iter().any(|header| header == "preflight"),
        "the case that used to grow `[preflight]` now grows nothing:\n{mixed_text}"
    );
}

/// The generated file is not only smaller, it still works: it loads, `cutver doctor` finds no drift,
/// and the loader reads the version from the first declared manifest — the fallback path, because the
/// scaffold writes no `[version] current_source` to point at one.
#[test]
fn the_scaffold_still_loads_and_its_first_manifest_is_the_source_of_truth() {
    let guard = FixtureGuard::new("init-minimal-primary");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("package.json", PACKAGE_JSON);

    let (text, parsed) = scaffold(fixture);
    assert!(
        parsed.get("version").is_none(),
        "there is no `[version]` table to name a source of truth, which is what makes this the \
         fallback path:\n{text}"
    );

    let detected = manifest_paths(&parsed);
    let first = detected.first().cloned().expect("the fixture has manifests to declare");

    let config = cutver::config::load(fixture.dir.join("cutver.toml"))
        .unwrap_or_else(|err| panic!("the generated file must load, got {err}:\n{text}"));
    assert_eq!(
        resolved(&config.version.current_source),
        resolved(fixture.dir.join(&first)),
        "with no `[version] current_source`, the loader takes the first declared manifest:\n{text}"
    );
    assert_eq!(
        config
            .primary_manifest()
            .map(|manifest| resolved(manifest.path.as_str())),
        Some(resolved(fixture.dir.join(&first))),
        "the loader's primary manifest is the same one:\n{text}"
    );

    // Doctor answers with no drift: exit 0 is "no drift", 2 would be "versions disagree".
    let out = cutver(fixture, &["doctor"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "`cutver doctor` finds no drift in the scaffold:\n{}\n{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let printed = stdout_of(&out);
    assert!(
        printed.contains(&first),
        "the Manifests row names the primary source of truth `{first}`:\n{printed}"
    );
    assert!(
        printed.contains("2 tracked"),
        "both declared manifests are tracked, so the row is about the fallback and not a single-file \
         special case:\n{printed}"
    );
}

/// `--no-template` still removes the template from the plan and from `[changelog]`, and the built-in
/// renderer keeps the key it needs to surface first-time contributors.
#[test]
fn no_template_still_drops_the_template_from_the_plan_and_from_the_changelog() {
    let guard = FixtureGuard::new("init-minimal-no-template");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);

    let out = cutver(fixture, &["config", "init", "--no-template", "--json"]);
    assert_eq!(out.status.code(), Some(0), "stderr:\n{}", stderr_of(&out));

    let plan: serde_json::Value =
        serde_json::from_str(stdout_of(&out).trim()).expect("`init --no-template --json` prints one object");
    assert_eq!(
        plan["files_written"],
        serde_json::json!(["cutver.toml", "CHANGELOG.md"]),
        "the template is not in the plan either: {plan}"
    );

    assert!(
        !fixture.dir.join(".github/templates/cutver/RELEASE.md").exists(),
        "--no-template writes no template"
    );

    let text = fixture.read("cutver.toml");
    let parsed: Value = toml::from_str(&text).expect("the generated file is TOML");
    assert!(
        parsed["changelog"].get("template_file").is_none(),
        "`--no-template` leaves no template path behind:\n{text}"
    );
    assert_eq!(parsed["changelog"]["mode"].as_str(), Some("conventional"), "{text}");
    assert_eq!(
        parsed["changelog"]["new_contributors"].as_bool(),
        Some(true),
        "the built-in renderer needs the key to surface first-time contributors:\n{text}"
    );
    assert_eq!(
        tables(&parsed),
        SCAFFOLD_TABLES
            .iter()
            .map(|table| table.to_string())
            .collect::<BTreeSet<_>>(),
        "`--no-template` changes the changelog keys, never the table set:\n{text}"
    );
}

/// `--dry-run` still reports the file list without writing, and the run that follows writes exactly
/// the plan its rehearsal reported — the configuration this change renames no key of.
#[test]
fn dry_run_still_reports_the_file_list_without_writing() {
    let guard = FixtureGuard::new("init-minimal-dry-run");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);

    let planned = cutver(fixture, &["config", "init", "--dry-run", "--json"]);
    assert_eq!(planned.status.code(), Some(0), "stderr:\n{}", stderr_of(&planned));
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&planned).trim()).expect("`init --dry-run --json` prints one object");
    assert_eq!(document["dry_run"], true, "{document}");
    let plan: Vec<String> = document["files_written"]
        .as_array()
        .expect("`files_written` lists the plan")
        .iter()
        .map(|file| file.as_str().expect("a planned file is a path").to_string())
        .collect();
    assert_eq!(
        plan,
        vec![
            "cutver.toml".to_string(),
            "CHANGELOG.md".to_string(),
            ".github/templates/cutver/RELEASE.md".to_string(),
        ],
        "the rehearsal names the same three files it did before the scaffold shrank: {document}"
    );
    for file in &plan {
        assert!(
            !fixture.dir.join(file).exists(),
            "`{file}` is planned, not written: {document}"
        );
    }

    let (_, written) = scaffold(fixture);
    assert!(
        written.get("preflight").is_none(),
        "the run that followed the rehearsal wrote the smaller scaffold"
    );
}

/// `--update` still appends: a new manifest is added at the end of the document and every other byte
/// of the file the user owns is left alone.
#[test]
fn update_still_appends_a_new_manifest_and_touches_nothing_else() {
    let guard = FixtureGuard::new("init-minimal-update");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    let (before, _) = scaffold(fixture);
    assert_eq!(
        cutver(fixture, &["config", "init", "--update"]).status.code(),
        Some(0),
        "an update with nothing new is a successful no-op"
    );
    let unchanged = fixture.read("cutver.toml");
    assert_eq!(
        unchanged, before,
        "an update that appends nothing writes nothing, so the file the user owns keeps its bytes"
    );

    fixture.write(
        "crates/nested/Cargo.toml",
        "[package]\nname = \"nested\"\nversion = \"1.2.3\"\n",
    );
    let out = cutver(fixture, &["config", "init", "--update"]);
    assert_eq!(out.status.code(), Some(0), "stderr:\n{}", stderr_of(&out));

    let after = fixture.read("cutver.toml");
    assert_eq!(
        after,
        format!("{before}\n[[manifest]]\npath = \"crates/nested/Cargo.toml\"\nkind = \"cargo-package\"\n"),
        "the update appends the new manifest and changes nothing else"
    );
}

/// With nothing detected the scaffold still hands over a starter file, and its one hint stays a
/// comment: the example is the one thing the smaller file is allowed to describe without declaring.
#[test]
fn a_directory_with_no_manifest_keeps_the_commented_example_and_nothing_else() {
    let guard = FixtureGuard::new("init-minimal-empty");
    let fixture = guard.fixture();

    let (text, parsed) = scaffold(fixture);

    for line in [
        "# [[manifest]]",
        "# path = \"Cargo.toml\"",
        "# kind = \"cargo-package\"",
    ] {
        assert!(
            text.contains(line),
            "an empty directory is still told how to declare its first manifest, in the line `{line}`:\n{text}"
        );
    }
    assert_eq!(
        table_shape(&text),
        vec!["manifest", "changelog", "git"],
        "the commented example is the only place the starter file names a manifest:\n{text}"
    );
    assert!(
        !tables(&parsed).contains("manifest"),
        "nothing was detected, so no manifest is declared:\n{text}"
    );
    assert!(
        fixture.dir.join("CHANGELOG.md").is_file(),
        "a starter changelog is still written next to the configuration"
    );
}
