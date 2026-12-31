//! Regression tests for #267: single authority for version normalization, config resolution,
//! and domain newtypes (`ManifestPath`, `TagPrefix`, `TagName`).

use std::fs;
use std::process::Command;

use cutver::config;
use cutver::git::{TagError, TagName, TagPrefix};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cutver")
}

#[test]
fn changelog_path_with_backslashes_normalizes_to_forward_slashes() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    )
    .expect("write Cargo.toml");
    fs::write(
        dir.path().join("cutver.toml"),
        r#"[version]
current_source = "Cargo.toml"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
path = "docs\\CHANGELOG.md"
"#,
    )
    .expect("write cutver.toml");

    let cfg = config::load(dir.path().join("cutver.toml")).expect("config should load");
    let cl = cfg.changelog.path.expect("changelog path must be present");
    assert!(
        !cl.as_str().contains('\\'),
        "changelog path leaked a backslash: {}",
        cl.as_str()
    );
    assert!(
        cl.as_str().ends_with("docs/CHANGELOG.md"),
        "expected normalized docs/CHANGELOG.md suffix, got {}",
        cl.as_str()
    );
}

#[test]
fn tag_prefix_format_tag_and_tag_name_deserialize_reject_invalid_refs() {
    let err = TagPrefix::new("bad prefix")
        .format_tag("1.0.0")
        .expect_err("invalid tag ref with whitespace must be rejected");
    assert!(
        matches!(err, TagError::InvalidCharacter(_)),
        "expected InvalidCharacter, got {err:?}"
    );

    let err = TagPrefix::new("release-")
        .format_tag("1.0.0.lock")
        .expect_err("tag ref ending with .lock must be rejected");
    assert!(
        matches!(err, TagError::EndsWithLock(_)),
        "expected EndsWithLock, got {err:?}"
    );

    let err =
        serde_json::from_str::<TagName>(r#""bad tag""#).expect_err("deserializing an invalid TagName must fail closed");
    assert!(
        err.to_string().contains("whitespace") || err.to_string().contains("control"),
        "expected validation error message, got {err}"
    );

    let valid: TagName = serde_json::from_str(r#""release-1.2.3""#).expect("valid TagName deserializes");
    assert_eq!(valid.as_str(), "release-1.2.3");
}

#[test]
fn changelog_show_matches_custom_tag_prefix_heading() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.2.0\"\n",
    )
    .expect("write Cargo.toml");
    fs::write(
        dir.path().join("cutver.toml"),
        r#"[version]
current_source = "Cargo.toml"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[git]
tag_prefix = "release-"

[changelog]
path = "CHANGELOG.md"
"#,
    )
    .expect("write cutver.toml");
    fs::write(
        dir.path().join("CHANGELOG.md"),
        "# Changelog\n\n## [release-1.2.0] - 2026-12-31\n\n### Features\n- custom prefix entry\n",
    )
    .expect("write CHANGELOG.md");

    let out = Command::new(bin())
        .args(["changelog", "show", "1.2.0"])
        .current_dir(dir.path())
        .output()
        .expect("run cutver changelog show");
    assert!(
        out.status.success(),
        "expected changelog show to succeed; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("custom prefix entry"),
        "expected custom prefix heading body in stdout, got:\n{stdout}"
    );
}

#[test]
fn malformed_explicit_config_fails_loudly() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("broken.toml"), "not = [valid toml").expect("write broken.toml");

    let out = Command::new(bin())
        .args(["--config", "broken.toml", "changelog", "latest"])
        .current_dir(dir.path())
        .output()
        .expect("run cutver with broken --config");
    assert!(
        !out.status.success(),
        "malformed explicit --config must fail loudly instead of falling back"
    );
}
