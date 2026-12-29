use super::*;

#[test]
fn reads_cargo_dependencies_across_sections_targets_and_workspace_table() {
    let manifest = r#"
[package]
name = "cutver"
version = "2.3.0"

[dependencies]
cutver-core = { version = "0.9.0", path = "crates/cutver-core" }
serde = "1"
alias = { package = "cutver-pdk", version = "0.3.0", optional = true }
inherited = { workspace = true }

[build-dependencies]
build-helper = { version = "0.1.0", path = "crates/build-helper" }

[dev-dependencies.test-kit]
version = "0.2.0"
path = "crates/test-kit"
optional = true

[target.'cfg(unix)'.dependencies]
unix-only = { version = "0.4.0", path = "crates/unix-only" }

[workspace.dependencies]
shared-core = { version = "0.9.0", path = "crates/cutver-core" }
"#;

    let declared = CargoEditor.read_dependencies(manifest).unwrap().unwrap();
    assert_eq!(declared.package_id.as_deref(), Some("cutver"));
    assert!(declared.dependencies.iter().any(|d| {
        d.name == "cutver-core"
            && d.requirement.as_deref() == Some("0.9.0")
            && d.kind == crate::workspace::DependencyKind::Normal
            && !d.optional
            && d.path.as_deref() == Some("crates/cutver-core")
    }));
    assert!(
        declared
            .dependencies
            .iter()
            .any(|d| { d.name == "cutver-pdk" && d.requirement.as_deref() == Some("0.3.0") && d.optional })
    );
    assert!(
        declared
            .dependencies
            .iter()
            .any(|d| { d.name == "build-helper" && d.kind == crate::workspace::DependencyKind::Build })
    );
    assert!(
        declared
            .dependencies
            .iter()
            .any(|d| { d.name == "test-kit" && d.kind == crate::workspace::DependencyKind::Dev && d.optional })
    );
    assert!(declared.dependencies.iter().any(|d| d.name == "unix-only"));
    assert!(declared.dependencies.iter().any(|d| d.name == "shared-core"));
    assert!(!declared.dependencies.iter().any(|d| d.name == "inherited"));
}

#[test]
fn reads_cargo_lock_distinguishing_local_and_registry_entries() {
    let lock = r#"
version = 4

[[package]]
name = "cutver"
version = "2.3.0"

[[package]]
name = "serde"
version = "1.0.219"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;

    let entries = CargoEditor.read_lockfile(lock).unwrap().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].package, "cutver");
    assert_eq!(entries[0].version, "2.3.0");
    assert!(entries[0].local);
    assert_eq!(entries[1].package, "serde");
    assert!(!entries[1].local);
}

#[test]
fn rewrites_cargo_dependency_requirement_surgically_preserving_comments_and_crlf() {
    let original = concat!(
        "[package]\r\n",
        "name = \"app\"\r\n",
        "version = \"2.0.0\" # keep\r\n",
        "\r\n",
        "[dependencies]\r\n",
        "alpha = { version = \"0.9.0\", path = \"crates/alpha\" } # inline\r\n",
        "alias = { package = \"beta\", version = \"^0.9.0\" }\r\n",
        "serde = \"1\" # external\r\n",
        "\r\n",
        "[target.'cfg(unix)'.dependencies]\r\n",
        "alpha = \"0.9.0\"\r\n",
        "\r\n",
        "[dev-dependencies.alpha]\r\n",
        "version = \"0.9.0\"\r\n",
        "path = \"crates/alpha\"\r\n",
        "\r\n",
        "[workspace.dependencies]\r\n",
        "alpha = { version = \"0.9.0\", path = \"crates/alpha\" }\r\n",
    );

    let updated = CargoEditor
        .write_dependency_requirement(
            original,
            "alpha",
            crate::workspace::DependencyKind::Normal,
            "0.9.0",
            "0.10.0",
        )
        .unwrap();

    assert!(updated.contains("version = \"2.0.0\" # keep\r\n"));
    assert!(updated.contains("alpha = { version = \"0.10.0\", path = \"crates/alpha\" } # inline\r\n"));
    assert!(updated.contains("alias = { package = \"beta\", version = \"^0.9.0\" }\r\n"));
    assert!(updated.contains("serde = \"1\" # external\r\n"));
    assert!(updated.contains("[target.'cfg(unix)'.dependencies]\r\nalpha = \"0.10.0\"\r\n"));
    assert!(updated.contains("[dev-dependencies.alpha]\r\nversion = \"0.9.0\"\r\n"));
    assert!(
        updated.contains("[workspace.dependencies]\r\nalpha = { version = \"0.10.0\", path = \"crates/alpha\" }\r\n")
    );

    let alias_updated = CargoEditor
        .write_dependency_requirement(
            &updated,
            "beta",
            crate::workspace::DependencyKind::Normal,
            "^0.9.0",
            "^0.10.0",
        )
        .unwrap();
    assert!(alias_updated.contains("alias = { package = \"beta\", version = \"^0.10.0\" }\r\n"));

    let dev_updated = CargoEditor
        .write_dependency_requirement(
            &alias_updated,
            "alpha",
            crate::workspace::DependencyKind::Dev,
            "0.9.0",
            "0.10.0",
        )
        .unwrap();
    assert!(dev_updated.contains("[dev-dependencies.alpha]\r\nversion = \"0.10.0\"\r\n"));

    let missing = CargoEditor.write_dependency_requirement(
        original,
        "alpha",
        crate::workspace::DependencyKind::Normal,
        "0.8.0",
        "0.10.0",
    );
    assert!(matches!(missing, Err(Error::TargetNotFound(_))));
}
