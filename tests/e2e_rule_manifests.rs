//! A0 manifest-kind rules: one end-to-end test per `ManifestKind`, each driving the real binary
//! through `release bump patch` and asserting the manifest carries the bumped version plus the
//! release commit. The catalog pins each of these tests as the evidence for its kind atom.

mod common;

use common::*;

/// The config tail every manifest fixture shares: a renderable changelog and a tagged, clean release.
const CONFIG_TAIL: &str = r#"[changelog]
path = "CHANGELOG.md"
entry_template = "Maintenance and updates."

[git]
tag_prefix = "v"
require_clean_tree = true
"#;

fn bump_patch(fixture: &Fixture) {
    let output = cutver_command(&fixture.dir)
        .args(["release", "bump", "patch"])
        .output()
        .expect("the cutver binary runs");
    assert!(
        output.status.success(),
        "bump patch must succeed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(head_commit_message(fixture), "chore(release): v1.2.4");
}

#[test]
fn a_json_manifest_reads_and_writes_the_version_through_the_binary() {
    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-json");
    let fixture = guard.fixture();
    fixture.write("package.json", PACKAGE_JSON);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

{CONFIG_TAIL}"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    assert!(fixture.read("package.json").contains("\"version\": \"1.2.4\""));
}

#[test]
fn a_cargo_package_manifest_reads_and_writes_the_version_through_the_binary() {
    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-cargo");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "Cargo.toml"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

{CONFIG_TAIL}"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    assert!(fixture.read("Cargo.toml").contains("version = \"1.2.4\""));
}

#[test]
fn a_gradle_manifest_reads_and_writes_version_name_and_code_through_the_binary() {
    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-gradle");
    let fixture = guard.fixture();
    fixture.write("android/build.gradle.kts", GRADLE_KTS);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "android/build.gradle.kts"

[[manifest]]
path = "android/build.gradle.kts"
kind = "gradle"
version_name_field = "versionName"
version_code_field = "versionCode"

{CONFIG_TAIL}"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    let gradle = fixture.read("android/build.gradle.kts");
    assert!(gradle.contains("versionName \"1.2.4\""), "{gradle}");
    assert!(gradle.contains("versionCode 43"), "{gradle}");
}

#[test]
fn a_regex_manifest_reads_and_writes_the_version_through_the_binary() {
    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-regex");
    let fixture = guard.fixture();
    fixture.write("version.txt", "release/v1.2.3\n");
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "version.txt"

[[manifest]]
path = "version.txt"
kind = "regex"
pattern = 'release/v([0-9]+\.[0-9]+\.[0-9]+)'
replacement = 'release/v{{{{version}}}}'

{CONFIG_TAIL}"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    assert_eq!(fixture.read("version.txt"), "release/v1.2.4\n");
}

#[test]
fn a_pyproject_manifest_reads_and_writes_the_version_through_the_binary() {
    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-pyproject");
    let fixture = guard.fixture();
    fixture.write(
        "pyproject.toml",
        "[project]\nname = \"demo\"\nversion = \"1.2.3\"\n",
    );
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "pyproject.toml"

[[manifest]]
path = "pyproject.toml"
kind = "pyproject"

{CONFIG_TAIL}"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    assert!(
        fixture.read("pyproject.toml").contains("version = \"1.2.4\""),
        "{}",
        fixture.read("pyproject.toml")
    );
}

#[test]
fn a_template_manifest_renders_the_release_into_its_sink_through_the_binary() {
    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-template");
    let fixture = guard.fixture();
    fixture.write("Cargo.toml", CARGO_TOML);
    fixture.write(
        "src/version.ts.jinja",
        "export const VERSION = \"{{ version }}\";\n",
    );
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "Cargo.toml"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[[manifest]]
path = "src/version.ts"
kind = "template"
template = "src/version.ts.jinja"

{CONFIG_TAIL}"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    let sink = fixture.read("src/version.ts");
    assert!(sink.contains("1.2.4"), "the rendered sink carries the release: {sink}");
}

#[cfg(unix)]
const PROBE_SCRIPT: &str = r#"#!/bin/sh
INPUT=$(cat)
case "$INPUT" in
  *'"operation":"write"'*)
    cat << 'JSON'
{"content": "version: 1.2.4\n"}
JSON
    ;;
  *)
    echo '{"version":"1.2.3"}'
    ;;
esac
"#;

#[cfg(unix)]
#[test]
fn a_plugin_manifest_reads_and_writes_the_version_through_the_binary() {
    use std::os::unix::fs::PermissionsExt;

    assert!(git_available());
    let guard = FixtureGuard::new("manifest-kind-plugin");
    let fixture = guard.fixture();

    let script = fixture.dir.join("probe.sh");
    fixture.write("probe.sh", PROBE_SCRIPT);
    let mut perms = std::fs::metadata(&script).expect("probe.sh exists").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).expect("probe.sh is executable");
    let script_path = script.to_string_lossy().replace('\\', "/");

    let chart_yaml = "version: 1.2.3\n";
    fixture.write("Chart.yaml", chart_yaml);
    fixture.write("CHANGELOG.md", CHANGELOG_MD);
    fixture.write(
        "cutver.toml",
        &format!(
            r#"[version]
current_source = "Chart.yaml"

[[manifest]]
path = "Chart.yaml"
kind = "plugin"
plugin = "probe"

{CONFIG_TAIL}
[plugins.probe]
runtime = "process"
command = "{script_path}"
capabilities = ["manifest.v1"]
manifest_match = ["Chart.yaml"]
"#
        ),
    );
    init_git_repo(fixture);
    initial_commit(fixture);

    bump_patch(fixture);

    assert_eq!(fixture.read("Chart.yaml"), "version: 1.2.4\n");
}
