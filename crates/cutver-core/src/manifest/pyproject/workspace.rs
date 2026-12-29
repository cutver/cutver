//! Python (`pyproject.toml`, `uv.lock`) workspace adapter for PEP 621, uv, and Poetry (ADR-0017).

use std::ops::Range;

use serde::Deserialize;
use toml_edit::{Array, DocumentMut, Formatted, Item, TableLike, Value};

use crate::manifest::Error;
use crate::workspace::{DeclaredDependencies, DeclaredDependency, DependencyKind, LockfileEntry, normalize_pkg_alias};

/// Extracts `[project].name` (or `[tool.poetry].name`) and declared dependencies from `pyproject.toml`.
pub(super) fn read_dependencies(content: &str) -> Result<DeclaredDependencies, Error> {
    let doc = content.parse::<DocumentMut>().map_err(|e| Error::Parse {
        kind: "pyproject-toml",
        detail: e.to_string(),
    })?;
    let package_id = doc
        .get("project")
        .and_then(|p| p.get("name"))
        .and_then(Item::as_str)
        .or_else(|| {
            doc.get("tool")
                .and_then(|t| t.get("poetry"))
                .and_then(|p| p.get("name"))
                .and_then(Item::as_str)
        })
        .map(str::to_string);

    let mut dependencies = Vec::new();
    if let Some(arr) = doc
        .get("project")
        .and_then(|p| p.get("dependencies"))
        .and_then(Item::as_array)
    {
        collect_pep508_array(arr, DependencyKind::Normal, false, &mut dependencies);
    }
    if let Some(opt_tbl) = doc
        .get("project")
        .and_then(|p| p.get("optional-dependencies"))
        .and_then(Item::as_table_like)
    {
        for (_extra, val) in opt_tbl.iter() {
            if let Some(arr) = val.as_array() {
                collect_pep508_array(arr, DependencyKind::Normal, true, &mut dependencies);
            }
        }
    }
    if let Some(groups) = doc.get("dependency-groups").and_then(Item::as_table_like) {
        for (_group, val) in groups.iter() {
            if let Some(arr) = val.as_array() {
                collect_pep508_array(arr, DependencyKind::Dev, false, &mut dependencies);
            }
        }
    }
    if let Some(poetry) = doc.get("tool").and_then(|t| t.get("poetry")) {
        if let Some(tbl) = poetry.get("dependencies").and_then(Item::as_table_like) {
            collect_poetry_table(tbl, DependencyKind::Normal, &mut dependencies);
        }
        if let Some(tbl) = poetry.get("dev-dependencies").and_then(Item::as_table_like) {
            collect_poetry_table(tbl, DependencyKind::Dev, &mut dependencies);
        }
        if let Some(groups) = poetry.get("group").and_then(Item::as_table_like) {
            for (group_name, group_item) in groups.iter() {
                let kind = if is_dev_group(group_name) {
                    DependencyKind::Dev
                } else {
                    DependencyKind::Normal
                };
                if let Some(tbl) = group_item.get("dependencies").and_then(Item::as_table_like) {
                    collect_poetry_table(tbl, kind, &mut dependencies);
                }
            }
        }
    }

    Ok(DeclaredDependencies {
        package_id,
        dependencies,
    })
}

/// Surgically rewrites matching dependency requirements in PEP 508 arrays and Poetry tables.
pub(super) fn write_dependency_requirement(
    content: &str,
    dependency: &str,
    kind: DependencyKind,
    current_requirement: &str,
    next_requirement: &str,
) -> Result<String, Error> {
    let mut doc = content.parse::<DocumentMut>().map_err(|e| Error::Parse {
        kind: "pyproject-toml",
        detail: e.to_string(),
    })?;
    let mut updated = 0usize;

    if kind == DependencyKind::Normal {
        if let Some(arr) = doc
            .get_mut("project")
            .and_then(|p| p.get_mut("dependencies"))
            .and_then(Item::as_array_mut)
        {
            updated += rewrite_pep508_array(arr, dependency, current_requirement, next_requirement);
        }
        if let Some(opt_tbl) = doc
            .get_mut("project")
            .and_then(|p| p.get_mut("optional-dependencies"))
            .and_then(Item::as_table_like_mut)
        {
            let keys: Vec<String> = opt_tbl.iter().map(|(k, _)| k.to_string()).collect();
            for key in keys {
                if let Some(arr) = opt_tbl.get_mut(&key).and_then(Item::as_array_mut) {
                    updated += rewrite_pep508_array(arr, dependency, current_requirement, next_requirement);
                }
            }
        }
    } else if kind == DependencyKind::Dev
        && let Some(groups) = doc.get_mut("dependency-groups").and_then(Item::as_table_like_mut)
    {
        let keys: Vec<String> = groups.iter().map(|(k, _)| k.to_string()).collect();
        for key in keys {
            if let Some(arr) = groups.get_mut(&key).and_then(Item::as_array_mut) {
                updated += rewrite_pep508_array(arr, dependency, current_requirement, next_requirement);
            }
        }
    }

    if let Some(poetry) = doc.get_mut("tool").and_then(|t| t.get_mut("poetry")) {
        if kind == DependencyKind::Normal
            && let Some(tbl) = poetry.get_mut("dependencies").and_then(Item::as_table_like_mut)
        {
            updated += rewrite_poetry_table(tbl, dependency, current_requirement, next_requirement);
        }
        if kind == DependencyKind::Dev
            && let Some(tbl) = poetry.get_mut("dev-dependencies").and_then(Item::as_table_like_mut)
        {
            updated += rewrite_poetry_table(tbl, dependency, current_requirement, next_requirement);
        }
        if let Some(groups) = poetry.get_mut("group").and_then(Item::as_table_like_mut) {
            let group_names: Vec<String> = groups.iter().map(|(k, _)| k.to_string()).collect();
            for gname in group_names {
                let gkind = if is_dev_group(&gname) {
                    DependencyKind::Dev
                } else {
                    DependencyKind::Normal
                };
                if gkind != kind {
                    continue;
                }
                if let Some(tbl) = groups
                    .get_mut(&gname)
                    .and_then(|g| g.get_mut("dependencies"))
                    .and_then(Item::as_table_like_mut)
                {
                    updated += rewrite_poetry_table(tbl, dependency, current_requirement, next_requirement);
                }
            }
        }
    }

    if updated == 0 {
        return Err(Error::TargetNotFound(format!("{dependency} ({current_requirement})")));
    }
    let rendered = doc.to_string();
    if content.contains("\r\n") && !rendered.contains("\r\n") {
        return Ok(rendered.replace('\n', "\r\n"));
    }
    Ok(rendered)
}

/// Parses local workspace `[[package]]` entries from a `uv.lock` TOML document.
pub(super) fn read_lockfile(content: &str) -> Result<Vec<LockfileEntry>, Error> {
    #[derive(Deserialize)]
    struct UvLock {
        #[serde(default)]
        package: Vec<UvPackage>,
    }
    #[derive(Deserialize)]
    struct UvPackage {
        name: String,
        #[serde(default)]
        version: Option<String>,
        #[serde(default)]
        source: Option<UvSource>,
    }
    #[derive(Deserialize)]
    struct UvSource {
        #[serde(default)]
        editable: Option<String>,
        #[serde(rename = "virtual", default)]
        is_virtual: Option<String>,
        #[serde(default)]
        directory: Option<String>,
    }
    let parsed: UvLock = toml::from_str(content).map_err(|e| Error::Parse {
        kind: "uv-lock",
        detail: e.to_string(),
    })?;
    Ok(parsed
        .package
        .into_iter()
        .filter_map(|pkg| {
            let version = pkg.version?;
            let local = pkg
                .source
                .is_some_and(|src| src.editable.is_some() || src.is_virtual.is_some() || src.directory.is_some());
            Some(LockfileEntry {
                package: pkg.name,
                version,
                local,
            })
        })
        .collect())
}

fn is_dev_group(group: &str) -> bool {
    matches!(group, "dev" | "test" | "tests" | "lint" | "typing")
}

fn collect_pep508_array(arr: &Array, kind: DependencyKind, optional: bool, out: &mut Vec<DeclaredDependency>) {
    for item in arr.iter() {
        let Some(raw) = item.as_str() else {
            continue;
        };
        let Some((name, req_span)) = parse_pep508_spec(raw) else {
            continue;
        };
        let requirement = req_span.map(|span| raw[span].trim().to_string());
        out.push(DeclaredDependency {
            name: name.to_string(),
            requirement,
            kind,
            optional,
            path: None,
        });
    }
}

fn rewrite_pep508_array(arr: &mut Array, dependency: &str, current_requirement: &str, next_requirement: &str) -> usize {
    let target_norm = normalize_pkg_alias(dependency);
    let mut updated = 0usize;
    for value in arr.iter_mut() {
        let Value::String(formatted) = value else {
            continue;
        };
        let raw = formatted.value().clone();
        let Some((name, Some(span))) = parse_pep508_spec(&raw) else {
            continue;
        };
        if name != dependency && normalize_pkg_alias(name) != target_norm {
            continue;
        }
        if raw[span.clone()].trim() != current_requirement {
            continue;
        }
        let mut next = raw.clone();
        next.replace_range(span, next_requirement);
        let decor = formatted.decor().clone();
        let mut replacement = Formatted::new(next);
        *replacement.decor_mut() = decor;
        *formatted = replacement;
        updated += 1;
    }
    updated
}

/// Parses a PEP 508 requirement into `(package_name, optional_version_spec_byte_span)`.
///
/// Direct URL references (`pkg @ file://...`) return `None` for the version span so they stay
/// in the DAG for cycle checks without failing SemVer validation.
fn parse_pep508_spec(raw: &str) -> Option<(&str, Option<Range<usize>>)> {
    let trimmed_start = raw.len() - raw.trim_start().len();
    let base_end = raw.find(';').unwrap_or(raw.len());
    let base = &raw[trimmed_start..base_end];
    if base.is_empty() {
        return None;
    }
    let name_end_rel = base
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .unwrap_or(base.len());
    if name_end_rel == 0 {
        return None;
    }
    let name = &base[..name_end_rel];
    let mut cursor = trimmed_start + name_end_rel;
    if raw[cursor..base_end].trim_start().starts_with('[') {
        let close_rel = raw[cursor..base_end].find(']')?;
        cursor += close_rel + 1;
    }
    let after = &raw[cursor..base_end];
    let ws = after.len() - after.trim_start().len();
    let spec_start = cursor + ws;
    let spec_end = spec_start + raw[spec_start..base_end].trim_end().len();
    let spec = &raw[spec_start..spec_end];
    if spec.is_empty() || spec.starts_with('@') {
        return Some((name, None));
    }
    let (inner_start, inner_end) = if let Some(inner) = spec.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        let leading = inner.len() - inner.trim_start().len();
        let s = spec_start + 1 + leading;
        (s, s + inner.trim().len())
    } else {
        (spec_start, spec_end)
    };
    Some((name, (inner_start < inner_end).then_some(inner_start..inner_end)))
}

fn collect_poetry_table(table: &dyn TableLike, kind: DependencyKind, out: &mut Vec<DeclaredDependency>) {
    for (key, item) in table.iter() {
        if key == "python" {
            continue;
        }
        let (requirement, optional, path) = match item {
            Item::Value(Value::String(s)) => (normalize_poetry_req(s.value()), false, None),
            Item::Value(Value::InlineTable(t)) => (
                t.get("version").and_then(Value::as_str).and_then(normalize_poetry_req),
                t.get("optional").and_then(Value::as_bool).unwrap_or(false),
                t.get("path").and_then(Value::as_str).map(str::to_string),
            ),
            Item::Table(t) => (
                t.get("version").and_then(Item::as_str).and_then(normalize_poetry_req),
                t.get("optional").and_then(Item::as_bool).unwrap_or(false),
                t.get("path").and_then(Item::as_str).map(str::to_string),
            ),
            _ => continue,
        };
        out.push(DeclaredDependency {
            name: key.to_string(),
            requirement,
            kind,
            optional,
            path,
        });
    }
}

fn rewrite_poetry_table(
    table: &mut dyn TableLike,
    dependency: &str,
    current_requirement: &str,
    next_requirement: &str,
) -> usize {
    let target_norm = normalize_pkg_alias(dependency);
    let keys: Vec<String> = table.iter().map(|(k, _)| k.to_string()).collect();
    let mut updated = 0usize;
    for key in keys {
        if key != dependency && normalize_pkg_alias(&key) != target_norm {
            continue;
        }
        let Some(item) = table.get_mut(&key) else {
            continue;
        };
        let slot = match item {
            Item::Value(Value::String(s)) => Some(s),
            Item::Value(Value::InlineTable(t)) => match t.get_mut("version") {
                Some(Value::String(s)) => Some(s),
                _ => None,
            },
            Item::Table(t) => match t.get_mut("version") {
                Some(Item::Value(Value::String(s))) => Some(s),
                _ => None,
            },
            _ => None,
        };
        if let Some(s) = slot
            && s.value() == current_requirement
        {
            let decor = s.decor().clone();
            let mut next = Formatted::new(next_requirement.to_string());
            *next.decor_mut() = decor;
            *s = next;
            updated += 1;
        }
    }
    updated
}

fn normalize_poetry_req(spec: &str) -> Option<String> {
    let trimmed = spec.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
