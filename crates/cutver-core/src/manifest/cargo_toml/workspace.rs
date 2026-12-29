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
