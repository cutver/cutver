use super::{Error, ManifestEditor};
use crate::workspace::{DeclaredDependencies, DependencyKind, LockfileEntry};
use semver::Version;
use toml_edit::{DocumentMut, Item, Value, value};

mod workspace;

/// Classification of a `Cargo.toml` manifest's version ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CargoManifestRole {
    /// Declares a literal `[package].version` and/or `[workspace.package].version`.
    Versioned,
    /// Declares `[package] version.workspace = true` without owning `[workspace.package].version`.
    WorkspaceInherited,
    /// Neither `[package].version` nor `[workspace.package].version` is declared.
    Unversioned,
}

#[derive(Debug)]
pub struct CargoEditor;

impl ManifestEditor for CargoEditor {
    fn read_version(&self, content: &str) -> Result<Version, Error> {
        let doc = parse_doc(content)?;
        let pkg_item = doc.get("package").and_then(|p| p.get("version"));
        let ws_item = workspace_version_item(&doc);

        if let Some(item) = pkg_item {
            if !is_workspace_inherited(item) {
                return parse_version_item(item, "package.version");
            }
            let Some(ws) = ws_item else {
                return Err(Error::WorkspaceInheritedVersion);
            };
            return parse_version_item(ws, "workspace.package.version");
        }

        let Some(ws) = ws_item else {
            return Err(Error::FieldNotFound("package.version".into()));
        };
        parse_version_item(ws, "workspace.package.version")
    }

    fn write_version(&self, content: &str, version: &Version) -> Result<String, Error> {
        let mut doc = parse_doc(content)?;
        let pkg_state = classify_version_slot(doc.get("package").and_then(|p| p.get("version")), "package.version")?;
        let ws_state = classify_version_slot(workspace_version_item(&doc), "workspace.package.version")?;

        let update_pkg = pkg_state == SlotState::Literal;
        let update_ws = ws_state == SlotState::Literal;
        if !update_pkg && !update_ws {
            return match pkg_state {
                SlotState::Inherited => Err(Error::WorkspaceInheritedVersion),
                SlotState::Absent | SlotState::Literal => Err(Error::FieldNotFound("package.version".into())),
            };
        }

        if update_pkg {
            let item = doc.get_mut("package").and_then(|p| p.get_mut("version"));
            apply_version_item(item, version);
        }
        if update_ws {
            let item = doc
                .get_mut("workspace")
                .and_then(|w| w.get_mut("package"))
                .and_then(|p| p.get_mut("version"));
            apply_version_item(item, version);
        }
        Ok(doc.to_string())
    }

    fn inherits_workspace_version(&self, content: &str) -> Result<bool, Error> {
        Ok(matches!(
            inspect_cargo_manifest(content)?,
            CargoManifestRole::WorkspaceInherited
        ))
    }

    fn read_dependencies(&self, content: &str) -> Result<Option<DeclaredDependencies>, Error> {
        workspace::read_dependencies(content).map(Some)
    }

    fn write_dependency_requirement(
        &self,
        content: &str,
        dependency: &str,
        kind: DependencyKind,
        current_requirement: &str,
        next_requirement: &str,
    ) -> Result<String, Error> {
        workspace::write_dependency_requirement(content, dependency, kind, current_requirement, next_requirement)
    }

    fn lockfile_paths(&self) -> Vec<String> {
        vec!["Cargo.lock".to_string()]
    }

    fn read_lockfile(&self, content: &str) -> Result<Option<Vec<LockfileEntry>>, Error> {
        workspace::read_lockfile(content).map(Some)
    }
}

/// Classifies a `Cargo.toml` document without performing filesystem I/O.
pub(crate) fn inspect_cargo_manifest(content: &str) -> Result<CargoManifestRole, Error> {
    let doc = parse_doc(content)?;
    let pkg_item = doc.get("package").and_then(|p| p.get("version"));
    let has_ws_version = workspace_version_item(&doc).is_some();

    let Some(item) = pkg_item else {
        return Ok(if has_ws_version {
            CargoManifestRole::Versioned
        } else {
            CargoManifestRole::Unversioned
        });
    };

    if is_workspace_inherited(item) && !has_ws_version {
        return Ok(CargoManifestRole::WorkspaceInherited);
    }
    Ok(CargoManifestRole::Versioned)
}

/// Reads `[workspace.package].version` from a `Cargo.toml` document if declared.
pub fn read_workspace_package_version(content: &str) -> Result<Option<Version>, Error> {
    let doc = parse_doc(content)?;
    let Some(item) = workspace_version_item(&doc) else {
        return Ok(None);
    };
    parse_version_item(item, "workspace.package.version").map(Some)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Absent,
    Literal,
    Inherited,
}

fn classify_version_slot(item: Option<&Item>, field: &str) -> Result<SlotState, Error> {
    let Some(item) = item else {
        return Ok(SlotState::Absent);
    };
    if is_workspace_inherited(item) {
        return Ok(SlotState::Inherited);
    }
    if item.as_str().is_none() {
        return Err(Error::NotAString(field.into()));
    }
    Ok(SlotState::Literal)
}

fn parse_doc(content: &str) -> Result<DocumentMut, Error> {
    content.parse::<DocumentMut>().map_err(|e| Error::Parse {
        kind: "cargo-toml",
        detail: e.to_string(),
    })
}

fn workspace_version_item(doc: &DocumentMut) -> Option<&Item> {
    doc.get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
}

fn is_workspace_inherited(item: &Item) -> bool {
    match item {
        Item::Table(t) => t.get("workspace").and_then(Item::as_bool) == Some(true),
        Item::Value(Value::InlineTable(t)) => t.get("workspace").and_then(Value::as_bool) == Some(true),
        Item::Value(_) | Item::ArrayOfTables(_) | Item::None => false,
    }
}

fn parse_version_item(item: &Item, field: &str) -> Result<Version, Error> {
    let Some(raw) = item.as_str() else {
        return Err(Error::NotAString(field.into()));
    };
    Version::parse(raw).map_err(|e| Error::InvalidVersion(raw.into(), e))
}

fn apply_version_item(item: Option<&mut Item>, version: &Version) {
    let Some(version_item) = item else {
        return;
    };
    let old_decor = version_item.as_value().map(|v| v.decor().clone());
    *version_item = value(version.to_string());
    if let (Some(v), Some(d)) = (version_item.as_value_mut(), old_decor) {
        *v.decor_mut() = d;
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod workspace_tests;
