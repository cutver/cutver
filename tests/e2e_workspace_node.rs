//! End-to-end tests for Node/JS/TS (`package.json`: npm, pnpm, bun) workspaces (ADR-0017).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cutver")
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "commit.gpgSign=false",
            "-c",
            "tag.gpgSign=false",
            "-c",
            "tag.forceSignAnnotated=false",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn init_repo(root: &Path) {
    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "Test User"]);
}

fn commit_all(root: &Path, msg: &str) {
    git(root, &["add", "."]);
    git(root, &["commit", "-m", msg]);
}

fn run_cutver(root: &Path, args: &[&str]) -> Output {
    Command::new(bin()).args(args).current_dir(root).output().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

#[test]
fn npm_package_lock_passes_when_matching_and_fails_when_stale() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "packages/core/package.json"
kind = "json"
field = "version"
package = "@acme/core"
primary = true

[[manifest]]
path = "packages/web/package.json"
kind = "json"
field = "version"
package = "@acme/web"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(
        root,
        "packages/core/package.json",
        "{\n  \"name\": \"@acme/core\",\n  \"version\": \"1.0.0\"\n}\n",
    );
    write(
        root,
        "packages/web/package.json",
        "{\n  \"name\": \"@acme/web\",\n  \"version\": \"1.0.0\",\n  \"dependencies\": {\n    \"@acme/core\": \"^1.0.0\"\n  }\n}\n",
    );
    write(
        root,
        "package-lock.json",
        r#"{
  "lockfileVersion": 3,
  "packages": {
    "packages/core": { "name": "@acme/core", "version": "1.0.0" },
    "packages/web": { "name": "@acme/web", "version": "1.0.0" },
    "node_modules/@acme/core": { "resolved": "packages/core", "link": true }
  }
}"#,
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init npm workspace");

    let ok_doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(ok_doc.status.code(), Some(0), "stderr: {}", stderr(&ok_doc));

    write(
        root,
        "package-lock.json",
        r#"{
  "lockfileVersion": 3,
  "packages": {
    "packages/core": { "name": "@acme/core", "version": "0.9.0" },
    "packages/web": { "name": "@acme/web", "version": "1.0.0" }
  }
}"#,
    );
    let stale_doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(stale_doc.status.code(), Some(2), "stderr: {}", stderr(&stale_doc));
    let json: serde_json::Value = serde_json::from_str(&stdout(&stale_doc)).unwrap();
    assert_eq!(
        json["workspace_drift"]["lockfile_mismatches"].as_array().map(Vec::len),
        Some(1)
    );
}

#[test]
fn pnpm_workspace_protocol_passes_doctor_and_cascades_pinned_ranges_only() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"

[[manifest]]
path = "packages/core/package.json"
kind = "json"
field = "version"
package = "@acme/core"
primary = true

[[manifest]]
path = "packages/web/package.json"
kind = "json"
field = "version"
package = "@acme/web"

[[manifest]]
path = "packages/cli/package.json"
kind = "json"
field = "version"
package = "@acme/cli"

[changelog]
path = "CHANGELOG.md"

[git]
floating_major_tag = false
"#,
    );
    write(
        root,
        "packages/core/package.json",
        "{\n  \"name\": \"@acme/core\",\n  \"version\": \"1.0.0\"\n}\n",
    );
    write(
        root,
        "packages/web/package.json",
        "{\n  \"name\": \"@acme/web\",\n  \"version\": \"2.0.0\",\n  \"dependencies\": {\n    \"@acme/core\": \"workspace:*\"\n  }\n}\n",
    );
    write(
        root,
        "packages/cli/package.json",
        "{\n  \"name\": \"@acme/cli\",\n  \"version\": \"0.5.0\",\n  \"dependencies\": {\n    \"@acme/core\": \"workspace:^1.0.0\"\n  }\n}\n",
    );
    write(root, "pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init pnpm workspace");

    let doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doc.status.code(), Some(0), "stderr: {}", stderr(&doc));

    let bump = run_cutver(root, &["release", "bump", "minor"]);
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));

    let web = fs::read_to_string(root.join("packages/web/package.json")).unwrap();
    let cli = fs::read_to_string(root.join("packages/cli/package.json")).unwrap();
    assert!(web.contains("\"workspace:*\""), "{web}");
    assert!(cli.contains("\"workspace:^1.1.0\""), "{cli}");
    assert!(cli.contains("\"version\": \"0.5.0\""), "{cli}");
}

#[test]
fn bun_lock_jsonc_and_scoped_independent_package_release_with_attestation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[workspace]
versioning = "independent"
release_units = "independent"

[[manifest]]
path = "packages/core/package.json"
kind = "json"
field = "version"
package = "@acme/core"
primary = true
changelog = "packages/core/CHANGELOG.md"

[[manifest]]
path = "packages/app/package.json"
kind = "json"
field = "version"
package = "@acme/app"
changelog = "packages/app/CHANGELOG.md"

[changelog]
path = "CHANGELOG.md"

[git]
floating_major_tag = false

[publish]
push = false
commands = ["echo published-{version}"]
"#,
    );
    write(
        root,
        "packages/core/package.json",
        "{\n  \"name\": \"@acme/core\",\n  \"version\": \"0.1.0\"\n}\n",
    );
    write(
        root,
        "packages/app/package.json",
        "{\n  \"name\": \"@acme/app\",\n  \"version\": \"1.0.0\",\n  \"dependencies\": {\n    \"@acme/core\": \"^0.1.0\"\n  }\n}\n",
    );
    write(
        root,
        "bun.lock",
        "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": {\n    \"packages/core\": { \"name\": \"@acme/core\", \"version\": \"0.1.0\", },\n    \"packages/app\": { \"name\": \"@acme/app\", \"version\": \"1.0.0\", },\n  },\n}\n",
    );
    write(root, "packages/core/CHANGELOG.md", "# Core\n");
    write(root, "packages/app/CHANGELOG.md", "# App\n");
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init bun workspace");
    git(root, &["tag", "-a", "@acme/core-v0.1.0", "-m", "@acme/core-v0.1.0"]);

    let doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doc.status.code(), Some(0), "stderr: {}", stderr(&doc));

    write(
        root,
        "packages/core/package.json",
        "{\n  \"name\": \"@acme/core\",\n  \"version\": \"0.1.0\",\n  \"description\": \"updated\"\n}\n",
    );
    commit_all(root, "feat(core): update api\n\nNO-BREAKING-CHANGE: additive");

    let bump = run_cutver(
        root,
        &[
            "release",
            "bump",
            "minor",
            "--package",
            "@acme/core",
            "--defer-publish",
            "--no-push",
        ],
    );
    assert_eq!(bump.status.code(), Some(0), "stderr: {}", stderr(&bump));
    let app = fs::read_to_string(root.join("packages/app/package.json")).unwrap();
    assert!(app.contains("\"@acme/core\": \"^0.2.0\""), "{app}");
    let head = git(root, &["rev-parse", "HEAD"]);

    let publish = run_cutver(
        root,
        &[
            "release",
            "publish",
            "--package",
            "@acme/core",
            "--tag",
            "@acme/core-v0.2.0",
            "--commit",
            &head,
            "--json",
        ],
    );
    assert_eq!(publish.status.code(), Some(0), "stderr: {}", stderr(&publish));

    let att_path = root.join(".cutver/attestations/acme--core-publish-1.json");
    assert!(att_path.is_file(), "expected sanitized scoped attestation");
    let att: serde_json::Value = serde_json::from_str(&fs::read_to_string(&att_path).unwrap()).unwrap();
    assert_eq!(att["package"], "@acme/core");
}

#[test]
fn polyglot_cargo_and_node_workspace_scopes_lockfiles_per_ecosystem() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(
        root,
        "cutver.toml",
        r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
package = "rust-core"
primary = true

[[manifest]]
path = "web/package.json"
kind = "json"
field = "version"
package = "web-app"

[changelog]
path = "CHANGELOG.md"
"#,
    );
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"rust-core\"\nversion = \"1.0.0\"\n",
    );
    write(root, "src/lib.rs", "pub fn v() -> u32 { 1 }\n");
    write(
        root,
        "Cargo.lock",
        "version = 4\n\n[[package]]\nname = \"rust-core\"\nversion = \"1.0.0\"\n",
    );
    write(
        root,
        "web/package.json",
        "{\n  \"name\": \"web-app\",\n  \"version\": \"1.0.0\"\n}\n",
    );
    write(
        root,
        "package-lock.json",
        r#"{
  "lockfileVersion": 3,
  "packages": {
    "web": { "name": "web-app", "version": "1.0.0" }
  }
}"#,
    );
    write(root, "CHANGELOG.md", "# Changelog\n");
    commit_all(root, "chore: init polyglot");

    let doc = run_cutver(root, &["doctor", "--json"]);
    assert_eq!(doc.status.code(), Some(0), "stderr: {}", stderr(&doc));
}
