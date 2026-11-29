//! Behaviour tests for the `[release_notes]` table: where notes live, and the adoption floor.
//!
//! The table exists so a notes gate can be configured per project instead of hardcoding
//! `.github/releases` in the checker. Two keys, both optional, and the same unknown-key gate every
//! other table gets.

fn load(toml: &str) -> Result<cutver::config::Config, cutver::config::ConfigError> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cutver.toml"), toml).unwrap();
    cutver::config::load(dir.path().join("cutver.toml"))
}

const MINIMAL: &str = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
"#;

#[test]
fn release_notes_table_is_accepted_with_its_two_keys() {
    let cfg = load(&format!(
        "{MINIMAL}\n[release_notes]\ndir = \"docs/notes\"\nsince = \"v0.20.0\"\n"
    ))
    .expect("[release_notes] is a declared table and must parse");
    assert_eq!(cfg.release_notes.dir, "docs/notes");
    assert_eq!(cfg.release_notes.since.as_deref(), Some("v0.20.0"));
}

#[test]
fn release_notes_table_defaults_to_the_github_convention() {
    let cfg = load(MINIMAL).expect("a config without [release_notes] must keep parsing");
    assert_eq!(cfg.release_notes.dir, ".github/releases");
    assert_eq!(cfg.release_notes.since, None, "no floor means every tag is in scope");
}

#[test]
fn unknown_key_in_release_notes_is_rejected_and_names_table_and_key() {
    let err = load(&format!("{MINIMAL}\n[release_notes]\ndirr = \"notes\"\n")).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("release_notes"), "error did not name the table: {msg}");
    assert!(msg.contains("dirr"), "error did not name the key: {msg}");
}
