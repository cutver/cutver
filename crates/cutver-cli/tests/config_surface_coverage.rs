//! Pins config surface accounting, reference documentation alignment, and safe default scope (#360).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const INIT_LIVE_TABLES: [&str; 4] = ["manifest", "changelog", "git", "hooks"];
const SUBCOMMAND_MUTATED_TABLES: [&str; 2] = ["gates", "plugins"];
const OPT_IN_DOCUMENTED_TABLES: [&str; 7] = [
    "version",
    "workspace",
    "artifact",
    "preflight",
    "release_notes",
    "publish",
    "needs",
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn parse_const_array(source: &str, const_name: &str) -> Vec<String> {
    let marker = format!("{const_name}: &[&str] = &[");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("missing `{const_name}` in keys.rs"));
    let rest = &source[start + marker.len()..];
    let end = rest.find("];").expect("closing `];` for const array");
    let body = &rest[..end];
    body.split('"').skip(1).step_by(2).map(ToString::to_string).collect()
}

#[test]
fn every_root_table_is_classified_and_every_key_is_documented() {
    let keys_src = fs::read_to_string(repo_root().join("crates/cutver-core/src/config/validation/keys.rs"))
        .expect("keys.rs readable");
    let tables_doc =
        fs::read_to_string(repo_root().join("docs/reference/configuration-tables.md")).expect("tables doc readable");
    let plugins_doc = fs::read_to_string(repo_root().join("docs/reference/plugins.md")).expect("plugins doc readable");
    let combined_docs = format!("{tables_doc}\n{plugins_doc}");

    let root_keys: BTreeSet<String> = parse_const_array(&keys_src, "ROOT_KEYS").into_iter().collect();
    let classified: BTreeSet<String> = INIT_LIVE_TABLES
        .into_iter()
        .chain(SUBCOMMAND_MUTATED_TABLES)
        .chain(OPT_IN_DOCUMENTED_TABLES)
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        root_keys, classified,
        "every ROOT_KEYS table must be explicitly classified into init-live, subcommand-mutated, or opt-in-documented"
    );

    let sections = [
        "VERSION_KEYS",
        "WORKSPACE_KEYS",
        "MANIFEST_KEYS",
        "CHANGELOG_KEYS",
        "GIT_KEYS",
        "RELEASE_NOTES_KEYS",
        "HOOKS_KEYS",
        "PUBLISH_KEYS",
        "ARTIFACT_KEYS",
        "GATES_KEYS",
        "GATES_TRUST_KEYS",
        "NEEDS_KEYS",
        "PLUGIN_KEYS",
        "PERMISSIONS_KEYS",
    ];
    for section in sections {
        for key in parse_const_array(&keys_src, section) {
            let needle = format!("`{key}`");
            assert!(
                combined_docs.contains(&needle),
                "config key `{key}` (from `{section}`) is missing from configuration-tables.md / plugins.md"
            );
        }
    }
}

#[test]
fn init_scaffold_keeps_risky_external_defaults_off_in_empty_and_rust_dirs() {
    let bin = env!("CARGO_BIN_EXE_cutver");

    let empty = tempfile::tempdir().unwrap();
    let empty_out = Command::new(bin)
        .current_dir(empty.path())
        .args(["config", "init"])
        .output()
        .unwrap();
    assert!(empty_out.status.success());
    let empty_toml = fs::read_to_string(empty.path().join("cutver.toml")).unwrap();
    let empty_parsed: toml::Value = toml::from_str(&empty_toml).unwrap();
    assert!(empty_parsed.get("publish").is_none());
    assert!(empty_parsed.get("gates").is_none());
    assert!(empty_parsed["git"].get("floating_major_tag").is_none());
    assert_eq!(empty_parsed["git"]["require_clean_tree"].as_bool(), Some(true));
    assert_eq!(empty_parsed["git"]["require_branch"].as_str(), Some("main"));

    let rust = tempfile::tempdir().unwrap();
    fs::write(
        rust.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let rust_out = Command::new(bin)
        .current_dir(rust.path())
        .args(["config", "init"])
        .output()
        .unwrap();
    assert!(rust_out.status.success());
    let rust_toml = fs::read_to_string(rust.path().join("cutver.toml")).unwrap();
    let rust_parsed: toml::Value = toml::from_str(&rust_toml).unwrap();
    assert!(rust_parsed.get("publish").is_none(), "first release must not auto-push");
    assert!(rust_parsed.get("gates").is_none());
    assert!(rust_parsed["git"].get("floating_major_tag").is_none());
    assert_eq!(
        rust_parsed["hooks"]["post_bump"].as_str(),
        Some("cargo check --workspace")
    );
}
