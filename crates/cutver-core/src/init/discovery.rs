use rayon::prelude::*;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 5;

const IGNORED_DIR_NAMES: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "venv",
    ".venv",
    "dist",
    "build",
    ".tox",
    "__pycache__",
    ".cargo",
    "vendor",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveredKind {
    CargoPackage,
    GoModule,
    Json {
        field: String,
    },
    Gradle {
        version_name_field: String,
        version_code_field: String,
    },
    Pyproject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredManifest {
    pub path: String,
    pub is_root: bool,
    pub kind: DiscoveredKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EcosystemHints {
    pub has_rust: bool,
    pub has_go: bool,
    pub has_node: bool,
    pub has_python: bool,
    pub has_uv_lock: bool,
}

impl EcosystemHints {
    fn merge(&mut self, other: &EcosystemHints) {
        self.has_rust |= other.has_rust;
        self.has_go |= other.has_go;
        self.has_node |= other.has_node;
        self.has_python |= other.has_python;
        self.has_uv_lock |= other.has_uv_lock;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryResult {
    pub manifests: Vec<DiscoveredManifest>,
    pub hints: EcosystemHints,
}

fn should_ignore_dir(name: &str) -> bool {
    name.starts_with('.') || IGNORED_DIR_NAMES.contains(&name)
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn scan_dir(
    root: &Path,
    current: &Path,
    depth: usize,
    manifests: &mut Vec<DiscoveredManifest>,
    hints: &mut EcosystemHints,
) -> io::Result<()> {
    let read_dir = match fs::read_dir(current) {
        Ok(rd) => rd,
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
        Err(e) => return Err(e),
    };

    let mut entries: Vec<fs::DirEntry> = Vec::new();
    for entry in read_dir {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        entries.push(entry);
    }
    entries.sort_by_key(|e| e.file_name());

    let mut subdirs: Vec<PathBuf> = Vec::new();
    let mut has_gradle_kts_in_dir = false;

    for entry in &entries {
        let name_os = entry.file_name();
        let name = name_os.to_string_lossy();
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };

        if file_type.is_dir() {
            if !should_ignore_dir(&name) && depth < MAX_DEPTH && !file_type.is_symlink() {
                subdirs.push(entry.path());
            }
            continue;
        }

        if !file_type.is_file() {
            continue;
        }

        match name.as_ref() {
            "Cargo.lock" => hints.has_rust = true,
            "go.sum" => hints.has_go = true,
            "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "bun.lock" | "bun.lockb" => hints.has_node = true,
            "uv.lock" => {
                hints.has_python = true;
                hints.has_uv_lock = true;
            }
            "build.gradle.kts" => has_gradle_kts_in_dir = true,
            _ => {}
        }

        let rel_path = match entry.path().strip_prefix(root) {
            Ok(p) => p.to_path_buf(),
            Err(_) => entry.path(),
        };
        let rel_str = normalize_path(&rel_path);
        let is_root = depth == 0;

        match name.as_ref() {
            "Cargo.toml" => {
                hints.has_rust = true;
                if should_discover_cargo_manifest(&entry.path()) {
                    manifests.push(DiscoveredManifest {
                        path: rel_str,
                        is_root,
                        kind: DiscoveredKind::CargoPackage,
                    });
                }
            }
            "go.mod" => {
                hints.has_go = true;
                manifests.push(DiscoveredManifest {
                    path: rel_str,
                    is_root,
                    kind: DiscoveredKind::GoModule,
                });
            }
            "package.json" => {
                hints.has_node = true;
                if should_discover_package_json(&entry.path()) {
                    manifests.push(DiscoveredManifest {
                        path: rel_str,
                        is_root,
                        kind: DiscoveredKind::Json {
                            field: "version".to_string(),
                        },
                    });
                }
            }
            "pyproject.toml" => {
                hints.has_python = true;
                if should_discover_pyproject(&entry.path()) {
                    manifests.push(DiscoveredManifest {
                        path: rel_str,
                        is_root,
                        kind: DiscoveredKind::Pyproject,
                    });
                }
            }
            "build.gradle.kts" => {
                manifests.push(DiscoveredManifest {
                    path: rel_str,
                    is_root,
                    kind: DiscoveredKind::Gradle {
                        version_name_field: "versionName".to_string(),
                        version_code_field: "versionCode".to_string(),
                    },
                });
            }
            "build.gradle" => {
                if !has_gradle_kts_in_dir {
                    manifests.push(DiscoveredManifest {
                        path: rel_str,
                        is_root,
                        kind: DiscoveredKind::Gradle {
                            version_name_field: "versionName".to_string(),
                            version_code_field: "versionCode".to_string(),
                        },
                    });
                }
            }
            "tauri.conf.json" => {
                manifests.push(DiscoveredManifest {
                    path: rel_str,
                    is_root: false,
                    kind: DiscoveredKind::Json {
                        field: "version".to_string(),
                    },
                });
            }
            _ => {}
        }
    }

    let child_results: Vec<(Vec<DiscoveredManifest>, EcosystemHints)> = subdirs
        .par_iter()
        .map(|subdir| {
            let mut sub_manifests = Vec::new();
            let mut sub_hints = EcosystemHints::default();
            scan_dir(root, subdir, depth + 1, &mut sub_manifests, &mut sub_hints)?;
            Ok((sub_manifests, sub_hints))
        })
        .collect::<io::Result<Vec<_>>>()?;

    for (sub_manifests, sub_hints) in child_results {
        manifests.extend(sub_manifests);
        hints.merge(&sub_hints);
    }

    Ok(())
}

fn should_discover_cargo_manifest(path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(path) else {
        return true;
    };
    use crate::manifest::cargo_toml::{CargoManifestRole, inspect_cargo_manifest};
    match inspect_cargo_manifest(&content) {
        Ok(CargoManifestRole::Versioned) | Err(_) => true,
        Ok(CargoManifestRole::WorkspaceInherited | CargoManifestRole::Unversioned) => false,
    }
}

fn should_discover_package_json(path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(path) else {
        return true;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) else {
        return true;
    };
    let is_workspace_root = value.get("workspaces").is_some();
    let has_version = value
        .get("version")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    !(is_workspace_root && !has_version)
}

fn should_discover_pyproject(path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(path) else {
        return true;
    };
    let Ok(value) = toml::from_str::<toml::Value>(&content) else {
        return true;
    };
    let is_uv_workspace = value
        .get("tool")
        .and_then(|t| t.get("uv"))
        .and_then(|u| u.get("workspace"))
        .is_some();
    let has_version = value
        .get("project")
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str)
        .is_some()
        || value
            .get("tool")
            .and_then(|t| t.get("poetry"))
            .and_then(|p| p.get("version"))
            .and_then(toml::Value::as_str)
            .is_some();
    !(is_uv_workspace && !has_version)
}

fn manifest_rank(m: &DiscoveredManifest) -> (u8, usize, u8, &str) {
    let root_rank = if m.is_root { 0 } else { 1 };
    let depth = m.path.matches('/').count();
    let type_rank = match (&m.kind, m.path.as_str()) {
        (DiscoveredKind::Json { .. }, "package.json") => 0,
        (DiscoveredKind::CargoPackage, "Cargo.toml") => 1,
        (DiscoveredKind::GoModule, "go.mod") => 1,
        (DiscoveredKind::Pyproject, _) => 2,
        (DiscoveredKind::Gradle { .. }, _) => 3,
        (DiscoveredKind::CargoPackage, _) => 4,
        (DiscoveredKind::GoModule, _) => 4,
        (DiscoveredKind::Json { .. }, p) if !p.ends_with("tauri.conf.json") => 5,
        (DiscoveredKind::Json { .. }, _) => 6,
    };
    (root_rank, depth, type_rank, &m.path)
}

pub fn sort_manifests(manifests: &mut [DiscoveredManifest]) {
    manifests.sort_by(|a, b| manifest_rank(a).cmp(&manifest_rank(b)));
}

pub fn discover_project(root: &Path) -> io::Result<DiscoveryResult> {
    let mut manifests = Vec::new();
    let mut hints = EcosystemHints::default();

    scan_dir(root, root, 0, &mut manifests, &mut hints)?;
    sort_manifests(&mut manifests);

    Ok(DiscoveryResult { manifests, hints })
}

#[cfg(test)]
mod tests;
