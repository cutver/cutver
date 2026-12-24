use super::*;

const FIXTURE: &str = r#"[package]
name = "cutver"
version = "0.1.0" # current
edition = "2024"

[dependencies]
clap = "4"
"#;

#[test]
fn reads_package_version() {
    let v = CargoEditor.read_version(FIXTURE).unwrap();
    assert_eq!(v, Version::parse("0.1.0").unwrap());
}

#[test]
fn writes_package_version_preserving_comments() {
    let out = CargoEditor
        .write_version(FIXTURE, &Version::parse("0.2.0").unwrap())
        .unwrap();
    assert!(out.contains(r#"version = "0.2.0" # current"#), "{out}");
    assert!(out.contains("name = \"cutver\""));
    assert!(out.contains("edition = \"2024\""));
    assert!(out.contains("[dependencies]"));
}

#[test]
fn fails_when_package_missing() {
    assert!(matches!(
        CargoEditor.read_version("[foo]"),
        Err(Error::FieldNotFound(_))
    ));
}

#[test]
fn fails_when_version_missing() {
    assert!(matches!(
        CargoEditor.read_version("[package]\nname = \"x\""),
        Err(Error::FieldNotFound(_))
    ));
}

#[test]
fn reads_and_writes_virtual_workspace_package_version_preserving_comments() {
    let manifest = r#"[workspace]
members = ["crates/*"]

[workspace.package]
version = "1.2.3" # workspace shared
edition = "2024"
"#;
    assert_eq!(inspect_cargo_manifest(manifest).unwrap(), CargoManifestRole::Versioned);
    assert_eq!(
        CargoEditor.read_version(manifest).unwrap(),
        Version::parse("1.2.3").unwrap()
    );
    assert_eq!(
        read_workspace_package_version(manifest).unwrap(),
        Some(Version::parse("1.2.3").unwrap())
    );
    assert!(!CargoEditor.inherits_workspace_version(manifest).unwrap());

    let updated = CargoEditor
        .write_version(manifest, &Version::parse("1.3.0").unwrap())
        .unwrap();
    assert!(updated.contains(r#"version = "1.3.0" # workspace shared"#), "{updated}");
    assert!(updated.contains("edition = \"2024\""));
}

#[test]
fn hybrid_root_with_inherited_package_version_updates_workspace_only() {
    let manifest = r#"[workspace]
members = ["crates/*"]

[workspace.package]
version = "2.0.0" # source

[package]
name = "app"
version.workspace = true
"#;
    assert_eq!(inspect_cargo_manifest(manifest).unwrap(), CargoManifestRole::Versioned);
    assert!(!CargoEditor.inherits_workspace_version(manifest).unwrap());
    assert_eq!(
        CargoEditor.read_version(manifest).unwrap(),
        Version::parse("2.0.0").unwrap()
    );

    let updated = CargoEditor
        .write_version(manifest, &Version::parse("2.1.0").unwrap())
        .unwrap();
    assert!(updated.contains(r#"version = "2.1.0" # source"#), "{updated}");
    assert!(updated.contains("version.workspace = true"), "{updated}");
}

#[test]
fn hybrid_root_with_both_literal_versions_updates_both() {
    let manifest = r#"[workspace]
members = ["crates/*"]

[workspace.package]
version = "1.0.0" # ws

[package]
name = "root"
version = "1.0.0" # pkg
"#;
    let updated = CargoEditor
        .write_version(manifest, &Version::parse("1.0.1").unwrap())
        .unwrap();
    assert!(updated.contains(r#"version = "1.0.1" # ws"#), "{updated}");
    assert!(updated.contains(r#"version = "1.0.1" # pkg"#), "{updated}");
}

#[test]
fn recognizes_all_three_workspace_inherited_spellings() {
    let cases = [
        "[package]\nname = \"a\"\nversion.workspace = true\n",
        "[package]\nname = \"b\"\nversion = { workspace = true }\n",
        "[package]\nname = \"c\"\n[package.version]\nworkspace = true\n",
    ];
    for manifest in cases {
        assert_eq!(
            inspect_cargo_manifest(manifest).unwrap(),
            CargoManifestRole::WorkspaceInherited,
            "{manifest}"
        );
        assert!(CargoEditor.inherits_workspace_version(manifest).unwrap(), "{manifest}");
        assert!(matches!(
            CargoEditor.read_version(manifest),
            Err(Error::WorkspaceInheritedVersion)
        ));
        assert!(matches!(
            CargoEditor.write_version(manifest, &Version::parse("0.2.0").unwrap()),
            Err(Error::WorkspaceInheritedVersion)
        ));
    }
}

#[test]
fn unversioned_virtual_workspace_is_classified_unversioned() {
    let manifest = "[workspace]\nmembers = [\"crates/*\"]\n";
    assert_eq!(
        inspect_cargo_manifest(manifest).unwrap(),
        CargoManifestRole::Unversioned
    );
    assert_eq!(read_workspace_package_version(manifest).unwrap(), None);
}
