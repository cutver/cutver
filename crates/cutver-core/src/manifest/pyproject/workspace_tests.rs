use super::PyprojectEditor;
use crate::manifest::ManifestEditor;
use crate::workspace::DependencyKind;

#[test]
fn reads_pep621_optional_dependency_groups_and_poetry() {
    let content = r#"[project]
name = "my-app"
version = "1.0.0"
dependencies = [
    "my_core[http]>=0.1.0,<1.0.0; python_version >= '3.11'",
    "my-exact==0.2.0",
    "local-mod @ file:///tmp/local",
]

[project.optional-dependencies]
extra = ["my-opt~=0.3.0"]

[dependency-groups]
dev = [
    { include-group = "lint" },
    "my-dev==0.1.0",
]

[tool.poetry.dependencies]
python = "^3.11"
poetry-lib = { version = "^1.2.0", optional = true }

[tool.poetry.group.test.dependencies]
pytest-helper = "^0.5.0"
"#;
    let editor = PyprojectEditor::new(None);
    let parsed = editor.read_dependencies(content).unwrap().unwrap();
    assert_eq!(parsed.package_id.as_deref(), Some("my-app"));

    let core = parsed.dependencies.iter().find(|d| d.name == "my_core").unwrap();
    assert_eq!(core.requirement.as_deref(), Some(">=0.1.0,<1.0.0"));
    assert_eq!(core.kind, DependencyKind::Normal);
    assert!(!core.optional);

    let local = parsed.dependencies.iter().find(|d| d.name == "local-mod").unwrap();
    assert_eq!(local.requirement, None);

    let opt = parsed.dependencies.iter().find(|d| d.name == "my-opt").unwrap();
    assert!(opt.optional);

    let dev = parsed.dependencies.iter().find(|d| d.name == "my-dev").unwrap();
    assert_eq!(dev.kind, DependencyKind::Dev);

    let poetry_lib = parsed.dependencies.iter().find(|d| d.name == "poetry-lib").unwrap();
    assert_eq!(poetry_lib.requirement.as_deref(), Some("^1.2.0"));
    assert!(poetry_lib.optional);

    let test_dep = parsed.dependencies.iter().find(|d| d.name == "pytest-helper").unwrap();
    assert_eq!(test_dep.kind, DependencyKind::Dev);
}

#[test]
fn rewrites_pep508_preserving_extras_markers_comments_and_crlf() {
    let content = "[project]\r\nname = \"app\"\r\nversion = \"1.0.0\"\r\ndependencies = [\r\n    \"my_core[http]==0.1.0; python_version >= '3.11'\", # pinned\r\n]\r\n";
    let editor = PyprojectEditor::new(None);
    let out = editor
        .write_dependency_requirement(content, "my_core", DependencyKind::Normal, "==0.1.0", "==0.2.0")
        .unwrap();
    assert!(
        out.contains("\"my_core[http]==0.2.0; python_version >= '3.11'\", # pinned\r\n"),
        "{out}"
    );
}

#[test]
fn parses_uv_lock_marking_editable_and_virtual_as_local() {
    let lock = r#"version = 1

[[package]]
name = "my-core"
version = "0.2.0"
source = { editable = "packages/core" }

[[package]]
name = "my-root"
version = "1.0.0"
source = { virtual = "." }

[[package]]
name = "requests"
version = "2.32.3"
source = { registry = "https://pypi.org/simple" }
"#;
    let editor = PyprojectEditor::new(None);
    let entries = editor.read_lockfile(lock).unwrap().unwrap();
    assert_eq!(entries.len(), 3);
    assert!(entries.iter().any(|e| e.package == "my-core" && e.local));
    assert!(entries.iter().any(|e| e.package == "my-root" && e.local));
    assert!(entries.iter().any(|e| e.package == "requests" && !e.local));
}
