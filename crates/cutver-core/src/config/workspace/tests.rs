use std::fs;
use std::path::Path;

use super::*;
use crate::config::load;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn parses_workspace_versioning_and_manifest_override() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n");
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"0.2.0\"\n",
    );
    write(
        root,
        "crates/b/Cargo.toml",
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "crates/a/Cargo.toml"
kind = "cargo-package"

[[manifest]]
path = "crates/b/Cargo.toml"
kind = "cargo-package"
versioning = "lockstep"
"#,
    );

    let cfg = load(root.join("cutver.toml")).unwrap();
    assert_eq!(cfg.workspace.versioning, VersioningMode::Independent);
    assert_eq!(cfg.manifest_versioning(&cfg.manifest[0]), VersioningMode::Lockstep);
    assert_eq!(cfg.manifest_versioning(&cfg.manifest[1]), VersioningMode::Independent);
    assert_eq!(cfg.manifest_versioning(&cfg.manifest[2]), VersioningMode::Lockstep);
}

#[test]
fn expands_glob_deterministically_with_explicit_override_precedence() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n");
    write(
        root,
        "crates/z/Cargo.toml",
        "[package]\nname = \"z\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"0.3.0\"\n",
    );
    write(
        root,
        "crates/m/Cargo.toml",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "./crates/a/Cargo.toml"
kind = "cargo-package"
package = "alpha"
versioning = "independent"

[[manifest]]
glob = "crates/*/Cargo.toml"
kind = "cargo-package"
"#,
    );

    let cfg = load(root.join("cutver.toml")).unwrap();
    let names: Vec<String> = cfg
        .manifest
        .iter()
        .map(|m| {
            Path::new(m.path.as_str())
                .strip_prefix(&cfg.root_dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert_eq!(
        names,
        vec![
            "Cargo.toml",
            "crates/a/Cargo.toml",
            "crates/m/Cargo.toml",
            "crates/z/Cargo.toml",
        ]
    );
    assert_eq!(cfg.manifest[1].versioning, Some(VersioningMode::Independent));
    assert_eq!(cfg.manifest[2].versioning, None);
}

#[test]
fn rejects_invalid_manifest_glob_combinations() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n");
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
    );

    let cases = [
        (
            "[[manifest]]\npath = \"Cargo.toml\"\nglob = \"crates/*/Cargo.toml\"\nkind = \"cargo-package\"\n",
            "both path",
        ),
        (
            "[[manifest]]\nglob = \"../*/Cargo.toml\"\nkind = \"cargo-package\"\n",
            "escapes the workspace",
        ),
        (
            "[[manifest]]\nglob = \"missing/*/Cargo.toml\"\nkind = \"cargo-package\"\n",
            "matched no files",
        ),
        (
            "[[manifest]]\nglob = \"crates/*/Cargo.toml\"\nprimary = true\nkind = \"cargo-package\"\n",
            "primary = true",
        ),
        (
            "[[manifest]]\nglob = \"crates/*/Cargo.toml\"\npackage = \"shared\"\nkind = \"cargo-package\"\n",
            "package = 'shared'",
        ),
        (
            "[[manifest]]\nglob = \"crates/*/Cargo.toml\"\nkind = \"template\"\n",
            "kind = \"template\"",
        ),
        (
            "[[manifest]]\nkind = \"cargo-package\"\n",
            "manifest path must not be empty",
        ),
    ];

    for (toml, expected) in cases {
        write(root, "cutver.toml", toml);
        let err = load(root.join("cutver.toml")).unwrap_err();
        assert!(err.to_string().contains(expected), "case={toml}\ngot={err}");
    }
}

#[test]
fn rejects_overlapping_globs_for_unclaimed_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n");
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
glob = "crates/*/Cargo.toml"
kind = "cargo-package"

[[manifest]]
glob = "crates/a/*.toml"
kind = "cargo-package"
"#,
    );

    let err = load(root.join("cutver.toml")).unwrap_err();
    assert!(matches!(err, ConfigError::DuplicateManifestPath(_)), "{err}");
}

#[test]
fn allows_glob_when_only_match_is_overridden_explicitly() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "crates/a/Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
glob = "crates/*/Cargo.toml"
kind = "cargo-package"
"#,
    );

    let cfg = load(root.join("cutver.toml")).unwrap();
    assert_eq!(cfg.manifest.len(), 1);
}

#[test]
fn rejects_independent_on_primary_or_template_sink() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n");
    write(root, "src/ver.rs.jinja", "{{ version }}");

    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true
versioning = "independent"
"#,
    );
    let err = load(root.join("cutver.toml")).unwrap_err();
    assert!(err.to_string().contains("primary manifest"), "{err}");

    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
primary = true

[[manifest]]
path = "src/ver.rs"
kind = "template"
template = "src/ver.rs.jinja"
versioning = "independent"
"#,
    );
    let err = load(root.join("cutver.toml")).unwrap_err();
    assert!(err.to_string().contains("template sink"), "{err}");
}
