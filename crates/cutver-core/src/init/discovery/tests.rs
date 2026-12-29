use super::*;
use std::fs;

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn tmp_id(prefix: &str) -> String {
    let n = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    format!("{}-{}-{}", prefix, std::process::id(), n)
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(tmp_id(name));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn write(&self, rel: &str, content: &str) {
        let p = self.path.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(p, content).unwrap();
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn discovers_cargo_root_and_subcrates() {
    let td = TestDir::new("disco-cargo");
    td.write("Cargo.toml", "[package]\nname = \"root\"\nversion = \"0.1.0\"\n");
    td.write(
        "crates/sub/Cargo.toml",
        "[package]\nname = \"sub\"\nversion = \"0.1.0\"\n",
    );
    td.write("target/debug/build/Cargo.toml", "[package]\nname = \"ignore\"\n");

    let res = discover_project(&td.path).unwrap();
    assert_eq!(res.manifests.len(), 2);
    assert_eq!(res.manifests[0].path, "Cargo.toml");
    assert!(res.manifests[0].is_root);
    assert_eq!(res.manifests[0].kind, DiscoveredKind::CargoPackage);

    assert_eq!(res.manifests[1].path, "crates/sub/Cargo.toml");
    assert!(!res.manifests[1].is_root);

    assert!(res.hints.has_rust);
    assert!(!res.hints.has_node);
}

#[test]
fn discovers_polyglot_and_orders_root_first() {
    let td = TestDir::new("disco-poly");
    td.write("package.json", r#"{"name": "app", "version": "1.0.0"}"#);
    td.write("Cargo.toml", "[package]\nname = \"core\"\nversion = \"1.0.0\"\n");
    td.write("src-tauri/tauri.conf.json", r#"{"version": "1.0.0"}"#);
    td.write("android/build.gradle.kts", "versionName \"1.0.0\"\nversionCode 1\n");

    let res = discover_project(&td.path).unwrap();
    assert_eq!(res.manifests.len(), 4);
    assert_eq!(res.manifests[0].path, "package.json");
    assert_eq!(res.manifests[1].path, "Cargo.toml");
    assert_eq!(res.manifests[2].path, "android/build.gradle.kts");
    assert_eq!(res.manifests[3].path, "src-tauri/tauri.conf.json");

    assert!(res.hints.has_rust);
    assert!(res.hints.has_node);
}

#[test]
fn skips_virtual_workspace_cargo_toml() {
    let td = TestDir::new("disco-vws");
    td.write("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    td.write(
        "crates/child/Cargo.toml",
        "[package]\nname = \"child\"\nversion = \"0.1.0\"\n",
    );

    let res = discover_project(&td.path).unwrap();
    assert_eq!(res.manifests.len(), 1);
    assert_eq!(res.manifests[0].path, "crates/child/Cargo.toml");
    assert!(res.hints.has_rust);
}

#[test]
fn skips_unversioned_node_and_uv_workspace_roots() {
    let td = TestDir::new("disco-poly-roots");
    td.write("package.json", r#"{"private": true, "workspaces": ["packages/*"]}"#);
    td.write("packages/web/package.json", r#"{"name": "web", "version": "1.0.0"}"#);
    td.write("pyproject.toml", "[tool.uv.workspace]\nmembers = [\"py/*\"]\n");
    td.write(
        "py/core/pyproject.toml",
        "[project]\nname = \"core\"\nversion = \"0.1.0\"\n",
    );

    let res = discover_project(&td.path).unwrap();
    let paths: Vec<&str> = res.manifests.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(paths, vec!["py/core/pyproject.toml", "packages/web/package.json"]);
}

#[test]
fn detects_python_and_uv_lock() {
    let td = TestDir::new("disco-py");
    td.write("pyproject.toml", "[project]\nversion = \"0.1.0\"\n");
    td.write("uv.lock", "version = 1\n");

    let res = discover_project(&td.path).unwrap();
    assert_eq!(res.manifests.len(), 1);
    assert_eq!(res.manifests[0].path, "pyproject.toml");
    assert_eq!(res.manifests[0].kind, DiscoveredKind::Pyproject);
    assert!(res.hints.has_python);
    assert!(res.hints.has_uv_lock);
}

#[test]
fn ignores_specified_directories() {
    let td = TestDir::new("disco-ignore");
    td.write("node_modules/pkg/package.json", "{}");
    td.write(".git/hooks/package.json", "{}");
    td.write("venv/lib/pyproject.toml", "");
    td.write(".venv/lib/pyproject.toml", "");
    td.write("build/package.json", "{}");
    td.write("dist/package.json", "{}");
    td.write("vendor/bundle/Cargo.toml", "");
    td.write(".cargo/config.toml", "");

    let res = discover_project(&td.path).unwrap();
    assert!(res.manifests.is_empty());
}
