//! The rule catalog's own contract: every file under `rules/` parses, every rule is well formed, every
//! atom derived from source is covered, and every enforced rule names a test that exists.
//!
//! Sibling of `tests/freeze_scope_list.rs`, which derives `CONTRACT.md`'s tables in both directions. This
//! suite does the same for `rules/*.toml`: a new exit code, failure code or schema version fails the build
//! until a rule names it, and an evidence path whose function disappeared fails the same way. The
//! catalog's prose lives in `rules/README.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

const LAYERS: [&str; 4] = ["A0", "A1", "A2", "A3"];
const KINDS: [&str; 10] = [
    "existence",
    "rejection",
    "transition",
    "determinism",
    "atomicity",
    "phase-order",
    "resume",
    "contract",
    "compatibility",
    "boundary",
];
const LEVELS: [&str; 2] = ["enforced", "target"];

#[derive(Deserialize)]
struct Catalog {
    domain: String,
    #[serde(default)]
    rule: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    layer: String,
    kind: String,
    level: String,
    statement: String,
    surface: String,
    #[serde(default)]
    covers: Vec<String>,
    evidence: Option<String>,
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn catalogs() -> Vec<(String, Catalog)> {
    let dir = root().join("rules");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("rules/ must be readable: {err}"))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "rules/ must hold at least one catalog");
    files
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).expect("a catalog must be readable");
            let catalog: Catalog =
                toml::from_str(&text).unwrap_or_else(|err| panic!("{} must parse: {err}", path.display()));
            let name = path
                .file_name()
                .expect("a catalog has a name")
                .to_string_lossy()
                .to_string();
            (name, catalog)
        })
        .collect()
}

/// A stable id is lowercase, dot-separated, at least three segments, each starting with a letter.
fn is_stable_id(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    segments.len() >= 3
        && segments.iter().all(|segment| {
            let mut chars = segment.chars();
            matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
                && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

#[test]
fn every_rule_is_well_formed_and_ids_are_unique() {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for (file, catalog) in catalogs() {
        assert!(!catalog.domain.trim().is_empty(), "{file}: a catalog names its domain");
        assert!(
            !catalog.rule.is_empty(),
            "{file}: a catalog with no rule states nothing"
        );
        for rule in &catalog.rule {
            assert!(
                is_stable_id(&rule.id),
                "{file}: id {} breaks the stable-id pattern",
                rule.id
            );
            if let Some(other) = seen.insert(rule.id.clone(), file.clone()) {
                panic!("rule id {} appears in both {other} and {file}", rule.id);
            }
            assert!(
                LAYERS.contains(&rule.layer.as_str()),
                "{file}: rule {} has layer {}",
                rule.id,
                rule.layer
            );
            assert!(
                KINDS.contains(&rule.kind.as_str()),
                "{file}: rule {} has kind {}",
                rule.id,
                rule.kind
            );
            assert!(
                LEVELS.contains(&rule.level.as_str()),
                "{file}: rule {} has level {}",
                rule.id,
                rule.level
            );
            assert!(
                rule.statement.ends_with('.') && rule.statement.len() > 20,
                "{file}: rule {} needs one normative sentence ending in a period: {:?}",
                rule.id,
                rule.statement
            );
            assert!(
                !rule.surface.trim().is_empty(),
                "{file}: rule {} names its surface",
                rule.id
            );
            match rule.level.as_str() {
                "enforced" => assert!(
                    rule.evidence.is_some(),
                    "{file}: enforced rule {} must name its test as path::test_fn",
                    rule.id
                ),
                _ => assert!(
                    rule.evidence.is_none(),
                    "{file}: target rule {} is declared debt and must not claim evidence",
                    rule.id
                ),
            }
        }
    }
}

#[test]
fn every_enforced_rule_names_a_test_that_exists() {
    let mut checked = 0;
    for (file, catalog) in catalogs() {
        for rule in &catalog.rule {
            let Some(evidence) = &rule.evidence else { continue };
            let (path, fn_name) = evidence
                .split_once("::")
                .unwrap_or_else(|| panic!("{file}: rule {} evidence must be path::test_fn: {evidence}", rule.id));
            assert!(
                path.starts_with("tests/") || path.contains("/tests/"),
                "{file}: rule {} evidence must live under tests/: {path}",
                rule.id
            );
            let text = fs::read_to_string(root().join(path))
                .unwrap_or_else(|err| panic!("{file}: rule {} names {path}, which is unreadable: {err}", rule.id));
            assert!(
                text.contains(&format!("fn {fn_name}(")),
                "{file}: rule {} names {fn_name}, and {path} declares no such test",
                rule.id
            );
            checked += 1;
        }
    }
    assert!(
        checked > 0,
        "the catalog must carry enforced evidence or it proves nothing"
    );
}

#[test]
fn every_derived_atom_is_covered_and_no_rule_covers_an_unknown_atom() {
    let derived = derived_atoms();
    let mut covered: BTreeSet<String> = BTreeSet::new();
    for (file, catalog) in catalogs() {
        for rule in &catalog.rule {
            for atom in &rule.covers {
                assert!(
                    derived.contains(atom),
                    "{file}: rule {} covers unknown atom {atom}",
                    rule.id
                );
                covered.insert(atom.clone());
            }
        }
    }
    let missing: Vec<&String> = derived.difference(&covered).collect();
    assert!(
        missing.is_empty(),
        "atoms derived from source with no rule covering them: {missing:?}"
    );
}

#[test]
fn the_derivations_only_see_the_published_atoms() {
    let exit_codes = exit_code_atoms();
    let expected: BTreeSet<String> = ["exit-code:0", "exit-code:1", "exit-code:2"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(
        exit_codes, expected,
        "docs/reference/cli.md Exit Codes table changed shape"
    );

    let failure_codes = failure_code_atoms();
    assert_eq!(
        failure_codes.len(),
        15,
        "a new or removed FailureCode needs its rule in rules/machine-contract.toml: {failure_codes:?}"
    );
    assert!(failure_codes.contains("failure-code:config"));
    assert!(failure_codes.contains("failure-code:promote"));
    assert!(failure_codes.contains("failure-code:report"));

    assert_eq!(schema_version_atom(), "schema-version:1");

    let kinds = manifest_kind_atoms();
    let expected: BTreeSet<String> = [
        "json",
        "cargo-package",
        "go-module",
        "gradle",
        "regex",
        "pyproject",
        "plugin",
        "template",
    ]
    .into_iter()
    .map(|kind| format!("manifest-kind:{kind}"))
    .collect();
    assert_eq!(kinds, expected, "ManifestKind variants changed shape");

    let config = config_atoms();
    let tables: BTreeSet<&String> = config.iter().filter(|atom| atom.starts_with("config-table:")).collect();
    assert_eq!(tables.len(), 13, "ROOT_KEYS changed shape: {tables:?}");
    assert!(config.contains("config-key:workspace.versioning"));
    assert!(config.contains("config-key:git.tag_prefix"));
    assert!(config.contains("config-key:permissions.filesystem"));
}

/// Every `*_KEYS` slice in keys.rs, with its key strings, in declaration order.
fn key_constants() -> Vec<(String, Vec<String>)> {
    let text = fs::read_to_string(root().join("crates/cutver-core/src/config/validation/keys.rs"))
        .expect("keys.rs must be readable");
    let mut constants: Vec<(String, Vec<String>)> = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if let Some(open) = trimmed.find("_KEYS: &[&str]") {
            let prefix = trimmed[..open]
                .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or("");
            current = Some((format!("{prefix}_KEYS"), Vec::new()));
        }
        let Some((_, keys)) = current.as_mut() else { continue };
        if let Some(eq) = trimmed.find("= &[") {
            keys.extend(quoted_strings(&trimmed[eq..]));
        } else {
            keys.extend(quoted_strings(trimmed));
        }
        if trimmed.ends_with("];") {
            constants.push(current.take().expect("a constant was open"));
        }
    }
    constants
}

fn quoted_strings(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut value = String::new();
        for next in chars.by_ref() {
            if next == '"' {
                break;
            }
            value.push(next);
        }
        found.push(value);
    }
    found
}

/// The catalog atom prefix each closed key set belongs to.
fn table_of(const_name: &str) -> Option<&'static str> {
    match const_name {
        "VERSION_KEYS" => Some("version"),
        "WORKSPACE_KEYS" => Some("workspace"),
        "MANIFEST_KEYS" => Some("manifest"),
        "CHANGELOG_KEYS" => Some("changelog"),
        "GIT_KEYS" => Some("git"),
        "RELEASE_NOTES_KEYS" => Some("release_notes"),
        "HOOKS_KEYS" => Some("hooks"),
        "PUBLISH_KEYS" => Some("publish"),
        "ARTIFACT_KEYS" => Some("artifact"),
        "GATES_KEYS" => Some("gates"),
        "GATES_TRUST_KEYS" => Some("gates.trust"),
        "NEEDS_KEYS" => Some("needs"),
        "PLUGIN_KEYS" => Some("plugins"),
        "PERMISSIONS_KEYS" => Some("permissions"),
        _ => None,
    }
}

fn config_atoms() -> BTreeSet<String> {
    let mut atoms = BTreeSet::new();
    for (name, keys) in key_constants() {
        if name == "ROOT_KEYS" {
            for key in keys {
                atoms.insert(format!("config-table:{key}"));
            }
            continue;
        }
        let table = table_of(&name).unwrap_or_else(|| {
            panic!("keys.rs declares {name}, which has no table mapping in tests/rule_suite_contract.rs")
        });
        for key in keys {
            atoms.insert(format!("config-key:{table}.{key}"));
        }
    }
    atoms
}

fn manifest_kind_atoms() -> BTreeSet<String> {
    let text = fs::read_to_string(root().join("crates/cutver-core/src/config/types.rs"))
        .expect("config/types.rs must be readable");
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.contains("enum ManifestKind {"))
        .expect("the ManifestKind enum is where the published kind strings live");
    let mut atoms = BTreeSet::new();
    for line in &lines[start + 1..] {
        if *line == "}" {
            break;
        }
        let Some(rest) = line.strip_prefix("    ") else {
            continue;
        };
        if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('#') {
            continue;
        }
        let variant: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if !variant.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            continue;
        }
        let mut kebab = String::new();
        for (index, c) in variant.chars().enumerate() {
            if c.is_ascii_uppercase() && index > 0 {
                kebab.push('-');
            }
            kebab.push(c.to_ascii_lowercase());
        }
        atoms.insert(format!("manifest-kind:{kebab}"));
    }
    atoms
}

fn derived_atoms() -> BTreeSet<String> {
    let mut atoms = exit_code_atoms();
    atoms.extend(failure_code_atoms());
    atoms.insert(schema_version_atom());
    atoms.extend(config_atoms());
    atoms.extend(manifest_kind_atoms());
    atoms
}

fn exit_code_atoms() -> BTreeSet<String> {
    let text = fs::read_to_string(root().join("docs/reference/cli.md")).expect("cli.md must be readable");
    let mut in_section = false;
    let mut atoms = BTreeSet::new();
    for line in text.lines() {
        if line.starts_with("## ") {
            in_section = line.trim() == "## Exit Codes";
            continue;
        }
        if !in_section || !line.starts_with("| `") {
            continue;
        }
        let rest = &line[3..];
        let end = rest
            .find('`')
            .unwrap_or_else(|| panic!("exit code row has no closing backtick: {line}"));
        let code = &rest[..end];
        assert!(
            code.chars().all(|c| c.is_ascii_digit()),
            "an exit code row must start with a number: {line}"
        );
        atoms.insert(format!("exit-code:{code}"));
    }
    atoms
}

fn failure_code_atoms() -> BTreeSet<String> {
    let text = fs::read_to_string(root().join("crates/cutver-core/src/contract/failure.rs"))
        .expect("contract/failure.rs must be readable");
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.contains("pub fn as_str(self)"))
        .expect("FailureCode::as_str is where the published code strings live");
    let mut atoms = BTreeSet::new();
    for line in &lines[start + 1..] {
        if *line == "    }" || line.trim_start().starts_with("pub fn") {
            break;
        }
        let Some((_, value)) = line.split_once("=>") else {
            continue;
        };
        let value = value.trim();
        let string = value
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix("\",").or_else(|| rest.strip_suffix('"')))
            .unwrap_or_else(|| panic!("a failure code arm must be a string literal: {line}"));
        atoms.insert(format!("failure-code:{string}"));
    }
    atoms
}

fn schema_version_atom() -> String {
    let text =
        fs::read_to_string(root().join("crates/cutver-core/src/contract.rs")).expect("contract.rs must be readable");
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with("pub const SCHEMA_VERSION: u32 ="))
        .expect("SCHEMA_VERSION is the published schema version");
    let value = line
        .split_once('=')
        .map(|(_, value)| value.trim().trim_end_matches(';'))
        .expect("the const carries a value");
    let version: u32 = value
        .parse()
        .unwrap_or_else(|_| panic!("SCHEMA_VERSION must be an integer literal: {line}"));
    format!("schema-version:{version}")
}
