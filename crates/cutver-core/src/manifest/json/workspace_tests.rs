use super::JsonEditor;
use crate::manifest::ManifestEditor;
use crate::workspace::DependencyKind;

#[test]
fn reads_node_dependencies_protocols_and_peer_meta() {
    let content = r#"{
  "name": "@acme/web",
  "version": "1.0.0",
  "dependencies": {
    "@acme/core": "^1.0.0",
    "lodash.merge": "workspace:^1.2.0",
    "local-tool": "file:../tool"
  },
  "peerDependencies": {
    "@acme/react": "^18.0.0"
  },
  "peerDependenciesMeta": {
    "@acme/react": { "optional": true }
  },
  "optionalDependencies": {
    "@acme/opt": "workspace:*"
  },
  "devDependencies": {
    "@acme/test": "~0.4.0"
  }
}"#;
    let editor = JsonEditor::new_for_path("version".into(), true);
    let parsed = editor.read_dependencies(content).unwrap().unwrap();
    assert_eq!(parsed.package_id.as_deref(), Some("@acme/web"));
    assert_eq!(parsed.dependencies.len(), 6);

    let core = parsed.dependencies.iter().find(|d| d.name == "@acme/core").unwrap();
    assert_eq!(core.requirement.as_deref(), Some("^1.0.0"));
    assert_eq!(core.kind, DependencyKind::Normal);
    assert!(!core.optional);

    let local = parsed.dependencies.iter().find(|d| d.name == "local-tool").unwrap();
    assert_eq!(local.requirement, None);

    let peer = parsed.dependencies.iter().find(|d| d.name == "@acme/react").unwrap();
    assert!(peer.optional);

    let dev = parsed.dependencies.iter().find(|d| d.name == "@acme/test").unwrap();
    assert_eq!(dev.kind, DependencyKind::Dev);
}

#[test]
fn rewrites_scoped_and_dotted_keys_preserving_formatting_and_crlf() {
    let content = "{\r\n  \"name\": \"@acme/web\",\r\n  \"version\": \"1.0.0\",\r\n  \"dependencies\": {\r\n    \"lodash.merge\": \"workspace:^1.0.0\",\r\n    \"@acme/core\": \"^1.0.0\"\r\n  }\r\n}\r\n";
    let editor = JsonEditor::new_for_path("version".into(), true);
    let updated = editor
        .write_dependency_requirement(
            content,
            "lodash.merge",
            DependencyKind::Normal,
            "workspace:^1.0.0",
            "workspace:^1.1.0",
        )
        .unwrap();
    assert!(updated.contains("    \"lodash.merge\": \"workspace:^1.1.0\",\r\n"));
    assert!(updated.contains("    \"@acme/core\": \"^1.0.0\"\r\n"));
}

#[test]
fn parses_npm_package_lock_v3_and_bun_lock_jsonc() {
    let npm_lock = r#"{
  "lockfileVersion": 3,
  "packages": {
    "": { "name": "root", "version": "1.0.0" },
    "packages/core": { "name": "@acme/core", "version": "0.2.0" },
    "node_modules/@acme/core": { "resolved": "packages/core", "link": true },
    "node_modules/chalk": { "version": "5.3.0", "resolved": "https://registry.npmjs.org/chalk/-/chalk-5.3.0.tgz" }
  }
}"#;
    let editor = JsonEditor::new_for_path("version".into(), true);
    let npm_entries = editor.read_lockfile(npm_lock).unwrap().unwrap();
    assert_eq!(npm_entries.len(), 2);
    assert!(
        npm_entries
            .iter()
            .any(|e| e.package == "@acme/core" && e.version == "0.2.0" && e.local)
    );

    let bun_lock = r#"{
  "lockfileVersion": 1,
  "workspaces": {
    "": { "name": "root", "version": "1.0.0", },
    "packages/core": { "name": "@acme/core", "version": "0.3.0", },
  },
}"#;
    let bun_entries = editor.read_lockfile(bun_lock).unwrap().unwrap();
    assert_eq!(bun_entries.len(), 2);
    assert!(
        bun_entries
            .iter()
            .any(|e| e.package == "@acme/core" && e.version == "0.3.0" && e.local)
    );
}

#[test]
fn non_package_json_skips_workspace_ports() {
    let editor = JsonEditor::new("version".into());
    assert!(editor.lockfile_paths().is_empty());
    assert!(
        editor
            .read_dependencies(r#"{"productName":"app","version":"1.0.0"}"#)
            .unwrap()
            .is_none()
    );
}
