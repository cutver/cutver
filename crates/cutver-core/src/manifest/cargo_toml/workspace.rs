//! Cargo adapter implementation for the ADR-0017 workspace dependency and lockfile port.

use serde::Deserialize;
use toml_edit::{DocumentMut, Item, TableLike, Value};

use crate::manifest::Error;
use crate::workspace::{DeclaredDependencies, DeclaredDependency, DependencyKind, LockfileEntry};

/// Extracts `[package].name` and all declared dependencies from a `Cargo.toml` document.
pub(super) fn read_dependencies(content: &str) -> Result<DeclaredDependencies, Error> {
    let doc = content.parse::<DocumentMut>().map_err(|e| Error::Parse {
        kind: "cargo-toml",
        detail: e.to_string(),
    })?;
    let package_id = doc
        .get("package")
        .and_then(|pkg| pkg.get("name"))
        .and_then(Item::as_str)
        .map(str::to_string);
    let mut dependencies = Vec::new();

    collect_dep_sections(doc.as_table(), &mut dependencies);

    if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
        for (_target, entry) in targets.iter() {
            if let Some(target_table) = entry.as_table_like() {
                collect_dep_sections(target_table, &mut dependencies);
            }
        }
    }

    if let Some(ws_deps) = doc
        .get("workspace")
        .and_then(|ws| ws.get("dependencies"))
        .and_then(Item::as_table_like)
    {
        collect_table(ws_deps, DependencyKind::Normal, &mut dependencies);
    }

    Ok(DeclaredDependencies {
        package_id,
        dependencies,
    })
}

/// Parses `[[package]]` entries from a `Cargo.lock` document.
pub(super) fn read_lockfile(content: &str) -> Result<Vec<LockfileEntry>, Error> {
    #[derive(Deserialize)]
    struct CargoLock {
        #[serde(default)]
        package: Vec<CargoLockPackage>,
    }
    #[derive(Deserialize)]
    struct CargoLockPackage {
        name: String,
        version: String,
        #[serde(default)]
        source: Option<String>,
    }
    let parsed: CargoLock = toml::from_str(content).map_err(|e| Error::Parse {
        kind: "cargo-lock",
        detail: e.to_string(),
    })?;
    Ok(parsed
        .package
        .into_iter()
        .map(|pkg| LockfileEntry {
            package: pkg.name,
            version: pkg.version,
            local: pkg.source.is_none(),
        })
        .collect())
}

/// Surgically rewrites matching dependency requirement strings in a `Cargo.toml` document.
pub(super) fn write_dependency_requirement(
    content: &str,
    dependency: &str,
    kind: DependencyKind,
    current_requirement: &str,
    next_requirement: &str,
) -> Result<String, Error> {
    let mut doc = content.parse::<DocumentMut>().map_err(|e| Error::Parse {
        kind: "cargo-toml",
        detail: e.to_string(),
    })?;
    let section = section_name(kind);
    let mut updated = 0usize;

    if let Some(table) = doc.get_mut(section).and_then(Item::as_table_like_mut) {
        updated += rewrite_table(table, dependency, current_requirement, next_requirement);
    }

    if let Some(targets) = doc.get_mut("target").and_then(Item::as_table_like_mut) {
        for (_target, entry) in targets.iter_mut() {
            if let Some(target_table) = entry.as_table_like_mut()
                && let Some(deps) = target_table.get_mut(section).and_then(Item::as_table_like_mut)
            {
                updated += rewrite_table(deps, dependency, current_requirement, next_requirement);
            }
        }
    }

    if kind == DependencyKind::Normal
        && let Some(ws_deps) = doc
            .get_mut("workspace")
            .and_then(|ws| ws.get_mut("dependencies"))
            .and_then(Item::as_table_like_mut)
    {
        updated += rewrite_table(ws_deps, dependency, current_requirement, next_requirement);
    }

    if updated == 0 {
        return Err(Error::TargetNotFound(format!(
            "{section}.{dependency} = \"{current_requirement}\""
        )));
    }
    let rendered = doc.to_string();
    if content.contains("\r\n") && !rendered.contains("\r\n") {
        return Ok(rendered.replace('\n', "\r\n"));
    }
    Ok(rendered)
}

fn section_name(kind: DependencyKind) -> &'static str {
    match kind {
        DependencyKind::Normal => "dependencies",
        DependencyKind::Build => "build-dependencies",
        DependencyKind::Dev => "dev-dependencies",
    }
}

fn rewrite_table(
    table: &mut dyn TableLike,
    dependency: &str,
    current_requirement: &str,
    next_requirement: &str,
) -> usize {
    let mut updated = 0usize;
    let keys: Vec<String> = table.iter().map(|(k, _)| k.to_string()).collect();
    for key in keys {
        let Some(item) = table.get_mut(&key) else {
            continue;
        };
        if rewrite_dep_item(&key, item, dependency, current_requirement, next_requirement) {
            updated += 1;
        }
    }
    updated
}

fn rewrite_dep_item(
    key: &str,
    item: &mut Item,
    dependency: &str,
    current_requirement: &str,
    next_requirement: &str,
) -> bool {
    match item {
        Item::Value(Value::String(s)) => {
            if key != dependency || s.value() != current_requirement {
                return false;
            }
            replace_string_value(s, next_requirement)
        }
        Item::Value(Value::InlineTable(t)) => {
            if t.get("workspace").and_then(Value::as_bool) == Some(true) {
                return false;
            }
            let name = t.get("package").and_then(Value::as_str).unwrap_or(key);
            if name != dependency {
                return false;
            }
            let Some(Value::String(s)) = t.get_mut("version") else {
                return false;
            };
            if s.value() != current_requirement {
                return false;
            }
            replace_string_value(s, next_requirement)
        }
        Item::Table(t) => {
            if t.get("workspace").and_then(Item::as_bool) == Some(true) {
                return false;
            }
            let name = t.get("package").and_then(Item::as_str).unwrap_or(key);
            if name != dependency {
                return false;
            }
            let Some(Item::Value(Value::String(s))) = t.get_mut("version") else {
                return false;
            };
            if s.value() != current_requirement {
                return false;
            }
            replace_string_value(s, next_requirement)
        }
        Item::Value(_) | Item::ArrayOfTables(_) | Item::None => false,
    }
}

fn replace_string_value(slot: &mut toml_edit::Formatted<String>, next_requirement: &str) -> bool {
    let decor = slot.decor().clone();
    let mut updated = toml_edit::Formatted::new(next_requirement.to_string());
    *updated.decor_mut() = decor;
    *slot = updated;
    true
}

fn collect_dep_sections(table: &dyn TableLike, out: &mut Vec<DeclaredDependency>) {
    for (section, kind) in [
        ("dependencies", DependencyKind::Normal),
        ("build-dependencies", DependencyKind::Build),
        ("dev-dependencies", DependencyKind::Dev),
    ] {
        let Some(deps) = table.get(section).and_then(Item::as_table_like) else {
            continue;
        };
        collect_table(deps, kind, out);
    }
}

fn collect_table(table: &dyn TableLike, kind: DependencyKind, out: &mut Vec<DeclaredDependency>) {
    for (key, item) in table.iter() {
        let Some(dep) = parse_dep_item(key, item, kind) else {
            continue;
        };
        out.push(dep);
    }
}

fn parse_dep_item(key: &str, item: &Item, kind: DependencyKind) -> Option<DeclaredDependency> {
    match item {
        Item::Value(Value::String(s)) => Some(DeclaredDependency {
            name: key.to_string(),
            requirement: Some(s.value().to_string()),
            kind,
            optional: false,
            path: None,
        }),
        Item::Value(Value::InlineTable(t)) => parse_inline_dep(key, t, kind),
        Item::Table(t) => parse_table_dep(key, t, kind),
        Item::Value(_) | Item::ArrayOfTables(_) | Item::None => None,
    }
}

fn parse_inline_dep(key: &str, table: &toml_edit::InlineTable, kind: DependencyKind) -> Option<DeclaredDependency> {
    if table.get("workspace").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let name = table.get("package").and_then(Value::as_str).unwrap_or(key).to_string();
    let requirement = table.get("version").and_then(Value::as_str).map(str::to_string);
    let optional = table.get("optional").and_then(Value::as_bool).unwrap_or(false);
    let path = table.get("path").and_then(Value::as_str).map(str::to_string);
    Some(DeclaredDependency {
        name,
        requirement,
        kind,
        optional,
        path,
    })
}

fn parse_table_dep(key: &str, table: &toml_edit::Table, kind: DependencyKind) -> Option<DeclaredDependency> {
    if table.get("workspace").and_then(Item::as_bool) == Some(true) {
        return None;
    }
    let name = table.get("package").and_then(Item::as_str).unwrap_or(key).to_string();
    let requirement = table.get("version").and_then(Item::as_str).map(str::to_string);
    let optional = table.get("optional").and_then(Item::as_bool).unwrap_or(false);
    let path = table.get("path").and_then(Item::as_str).map(str::to_string);
    Some(DeclaredDependency {
        name,
        requirement,
        kind,
        optional,
        path,
    })
}
