//! The accepted-key tables, after the 1.0.0 removal: what still loads, and what no longer does.
//!
//! `cutver.toml` is a closed document — an unrecognised key is a hard error — so the key lists in
//! `crates/cutver-core/src/config/validation/keys.rs` and the derived structs beside them are the
//! format other people's files are written against: a key dropped by accident is a release that breaks
//! configurations nobody asked about. 1.0.0 deliberately dropped three spellings (`[version] source`,
//! `[project]`, `[project].name`) and two `kind` values, so the tables are exactly where that change
//! needs a pin in both directions: every key that survived still loads, and every removed spelling is
//! refused with the variant that names it.
//!
//! Only the public loader is used. A test that read `keys.rs` directly would pass while the document a
//! user writes stopped loading.

use std::fs;

use cutver::config::{self, ConfigError, ManifestKind};
use tempfile::TempDir;

/// A workspace whose `cutver.toml` is `toml`; the loader resolves paths against the directory it reads.
fn load(toml: &str) -> Result<config::Config, ConfigError> {
    let dir = TempDir::new().expect("a temporary workspace");
    fs::write(dir.path().join("cutver.toml"), toml).expect("writing cutver.toml");
    config::load(dir.path().join("cutver.toml"))
}

/// Every surviving root table, each with a key that would be rejected if the table had lost its entry
/// in the root key set. One document, because a missing root key fails the whole load.
#[test]
fn every_root_table_the_documentation_carries_still_loads() {
    let toml = r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[artifact]]
glob = "dist/*.tar.gz"
at_least = 2

[preflight]
format = "cargo fmt --all --check"

[changelog]
path = "CHANGELOG.md"
mode = "conventional"

[git]
tag_prefix = "v"
require_clean_tree = true

[release_notes]
since = "v1.0.0"

[hooks]
default_timeout = 60
post_bump = "cargo check"

[publish]
push = true
commands = ["cargo publish"]

[gates]
dir = ".cutver/attestations"
require = ["ci"]

[needs.publish]
env = ["CARGO_REGISTRY_TOKEN"]

[plugins.probe]
runtime = "process"
command = "probe"
capabilities = []
permissions = { env = ["TOKEN"] }
"#;

    let cfg = load(toml).unwrap_or_else(|err| panic!("every root table must still load, got: {err}"));
    assert_eq!(cfg.artifact.len(), 1, "`[[artifact]]` still parses");
    assert_eq!(cfg.preflight.len(), 1, "`[preflight]` still parses");
    assert!(
        cfg.changelog
            .path
            .as_deref()
            .is_some_and(|path| path.ends_with("CHANGELOG.md")),
        "`[changelog]` still parses: {:?}",
        cfg.changelog.path
    );
    assert!(cfg.git.require_clean_tree, "`[git]` still parses");
    assert_eq!(
        cfg.release_notes.since.as_deref(),
        Some("v1.0.0"),
        "`[release_notes]` still parses"
    );
    assert_eq!(cfg.hooks.default_timeout, Some(60), "`[hooks]` still parses");
    assert!(cfg.publish.push, "`[publish]` still parses");
    assert_eq!(
        cfg.gates.require.iter().map(|gate| gate.as_str()).collect::<Vec<_>>(),
        vec!["ci"],
        "`[gates]` still parses"
    );
    assert_eq!(
        cfg.needs.publish.env,
        vec!["CARGO_REGISTRY_TOKEN"],
        "`[needs.<phase>]` still parses"
    );
    assert_eq!(cfg.plugins.len(), 1, "`[plugins.<name>]` still parses");
}

/// `[version]` lost one key and kept the other three: `current_source`, `strategy` and `plugin`.
#[test]
fn every_version_key_that_survived_still_loads() {
    let cfg = load(
        r#"[version]
current_source = "package.json"
strategy = "plugin"
plugin = "cutver-semver"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"
"#,
    )
    .expect("the three surviving `[version]` keys must still load");

    // Every configured path is resolved against the directory `cutver.toml` sits in, as it always was.
    assert!(
        cfg.version.current_source.ends_with("package.json"),
        "{:?}",
        cfg.version.current_source
    );
    assert_eq!(cfg.version.strategy, "plugin");
    assert_eq!(cfg.version.plugin.as_deref(), Some("cutver-semver"));
}

/// Every canonical `kind` still dispatches, so removing the two legacy aliases removed spellings rather
/// than a parser. The union of the kinds' keys is what `[[manifest]]` accepts.
#[test]
fn every_canonical_manifest_kind_still_loads() {
    let cfg = load(
        r#"[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[[manifest]]
path = "pyproject.toml"
kind = "pyproject"
table = "tool.poetry"

[[manifest]]
path = "app/build.gradle.kts"
kind = "gradle"
version_name_field = "versionName"
version_code_field = "versionCode"

[[manifest]]
path = "version.txt"
kind = "regex"
pattern = 'v\d+'
replacement = 'v{{version}}'

[[manifest]]
path = "plugin.txt"
kind = "plugin"

[[manifest]]
path = "out.h"
kind = "template"
template = "in.h.jinja"
"#,
    )
    .expect("every canonical kind must still load");

    assert_eq!(cfg.manifest.len(), 7);
    assert!(matches!(cfg.manifest[0].kind, ManifestKind::CargoPackage));
    assert!(matches!(cfg.manifest[2].kind, ManifestKind::Pyproject { .. }));
    assert!(matches!(cfg.manifest[6].kind, ManifestKind::Template { .. }));
}

/// The removal, at the loader: each spelling the table used to rank is answered with the variant that
/// names it. The rendered sentence is pinned in `tests/config_deprecations.rs`; this pins the shape the
/// library's callers match on.
#[test]
fn every_removed_spelling_is_refused_by_the_loader() {
    let base = "[[manifest]]\npath = \"package.json\"\nkind = \"json\"\nfield = \"version\"\n";

    for (document, table, key) in [
        (
            format!("[version]\nsource = \"package.json\"\n\n{base}"),
            "version",
            "source",
        ),
        (format!("[project]\nname = \"probe\"\n\n{base}"), "project", "name"),
    ] {
        match load(&document) {
            Err(ConfigError::UnknownKey {
                table: got_table,
                key: got_key,
            }) => {
                assert_eq!(
                    (got_table.as_str(), got_key.as_str()),
                    (table, key),
                    "document: {document}"
                );
            }
            other => panic!("`[{table}] {key}` must be an unknown key, got: {other:?}"),
        }
    }

    // `[project]` on its own has no key to name, so the document's unknown top-level key is what the
    // answer names.
    match load(&format!("[project]\n\n{base}")) {
        Err(ConfigError::UnknownRootKey { key }) => assert_eq!(key, "project"),
        other => panic!("an empty `[project]` must be an unknown top-level key, got: {other:?}"),
    }
}

/// The two inert `strategy` values were values, not keys: the key stayed, so both still load, and
/// neither is rewritten on the way in.
#[test]
fn the_two_inert_strategy_values_still_load_unchanged() {
    for strategy in ["manual", "conventional", "plugin"] {
        let cfg = load(&format!(
            "[version]\nstrategy = \"{strategy}\"\n\n[[manifest]]\npath = \"package.json\"\nkind = \"json\"\nfield = \"version\"\n"
        ))
        .unwrap_or_else(|err| panic!("`strategy = \"{strategy}\"` must still load, got: {err}"));
        assert_eq!(cfg.version.strategy, strategy);
    }
}
