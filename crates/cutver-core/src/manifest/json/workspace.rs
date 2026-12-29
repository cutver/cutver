//! Node/JS/TS (`package.json`, `package-lock.json`, `bun.lock`) workspace adapter (ADR-0017).

use serde_json::Value;

use crate::manifest::{Error, json_scan};
use crate::workspace::{DeclaredDependencies, DeclaredDependency, DependencyKind, LockfileEntry};

const NON_VERSION_PREFIXES: &[&str] = &[
    "file:", "link:", "portal:", "catalog:", "patch:", "git+", "git://", "http://", "https://", "github:", "npm:",
];

/// Extracts `name` and declared dependencies from a `package.json` document.
pub(super) fn read_dependencies(content: &str) -> Result<Option<DeclaredDependencies>, Error> {
    let value: Value = serde_json::from_str(content).map_err(|e| Error::Parse {
        kind: "package-json",
        detail: e.to_string(),
    })?;
    let Some(obj) = value.as_object() else {
        return Ok(None);
    };
    let package_id = obj
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let peer_meta = obj.get("peerDependenciesMeta").and_then(Value::as_object);
    let mut dependencies = Vec::new();

    for (section, kind, default_optional) in [
        ("dependencies", DependencyKind::Normal, false),
        ("peerDependencies", DependencyKind::Normal, false),
        ("optionalDependencies", DependencyKind::Normal, true),
        ("devDependencies", DependencyKind::Dev, false),
    ] {
        let Some(table) = obj.get(section).and_then(Value::as_object) else {
            continue;
        };
        for (name, spec_val) in table {
            let Some(spec) = spec_val.as_str() else {
                continue;
            };
            let optional = if section == "peerDependencies" {
                peer_meta
                    .and_then(|m| m.get(name))
                    .and_then(Value::as_object)
                    .and_then(|meta| meta.get("optional"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            } else {
                default_optional
            };
            dependencies.push(DeclaredDependency {
                name: name.clone(),
                requirement: normalize_requirement(spec),
                kind,
                optional,
                path: None,
            });
        }
    }

    Ok(Some(DeclaredDependencies {
        package_id,
        dependencies,
    }))
}

/// Surgically replaces matching dependency version strings in `package.json`.
pub(super) fn write_dependency_requirement(
    content: &str,
    dependency: &str,
    kind: DependencyKind,
    current_requirement: &str,
    next_requirement: &str,
) -> Result<String, Error> {
    let value: Value = serde_json::from_str(content).map_err(|e| Error::Parse {
        kind: "package-json",
        detail: e.to_string(),
    })?;
    let sections: &[&str] = match kind {
        DependencyKind::Normal => &["dependencies", "peerDependencies", "optionalDependencies"],
        DependencyKind::Dev => &["devDependencies"],
        DependencyKind::Build => &[],
    };
    let mut replacements = Vec::new();
    for section in sections {
        let current_val = value
            .get(*section)
            .and_then(Value::as_object)
            .and_then(|map| map.get(dependency))
            .and_then(Value::as_str);
        if current_val != Some(current_requirement) {
            continue;
        }
        let span = json_scan::find_string_value_by_keys(content, &[section, dependency])?;
        replacements.push(span);
    }
    if replacements.is_empty() {
        return Err(Error::TargetNotFound(format!(
            "{dependency} = \"{current_requirement}\""
        )));
    }
    replacements.sort_by_key(|r| std::cmp::Reverse(r.start));
    let encoded = serde_json::to_string(next_requirement).map_err(|e| Error::Parse {
        kind: "package-json",
        detail: e.to_string(),
    })?;
    let mut out = content.to_string();
    for span in replacements {
        out.replace_range(span, &encoded);
    }
    Ok(out)
}

/// Reads local workspace package entries from `package-lock.json` (v2/v3) or `bun.lock` (JSONC).
pub(super) fn read_lockfile(content: &str) -> Result<Option<Vec<LockfileEntry>>, Error> {
    let cleaned = strip_jsonc_trailing_commas(content);
    let value: Value = serde_json::from_str(&cleaned).map_err(|e| Error::Parse {
        kind: "node-lockfile",
        detail: e.to_string(),
    })?;
    if let Some(packages) = value.get("packages").and_then(Value::as_object) {
        return Ok(Some(parse_npm_lock_packages(packages)));
    }
    if let Some(workspaces) = value.get("workspaces").and_then(Value::as_object) {
        return Ok(Some(parse_bun_lock_workspaces(workspaces)));
    }
    Ok(None)
}

fn normalize_requirement(spec: &str) -> Option<String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || NON_VERSION_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
        return None;
    }
    Some(trimmed.to_string())
}

fn parse_npm_lock_packages(packages: &serde_json::Map<String, Value>) -> Vec<LockfileEntry> {
    let mut entries = Vec::new();
    for (key, entry) in packages {
        if key.contains("node_modules/") {
            continue;
        }
        let Some(obj) = entry.as_object() else {
            continue;
        };
        if obj.get("link").and_then(Value::as_bool) == Some(true) || obj.contains_key("resolved") {
            continue;
        }
        let Some(version) = obj.get("version").and_then(Value::as_str) else {
            continue;
        };
        let package = obj.get("name").and_then(Value::as_str).map(str::to_string).or_else(|| {
            (!key.is_empty())
                .then(|| key.rsplit('/').next().map(str::to_string))
                .flatten()
        });
        let Some(package) = package else {
            continue;
        };
        entries.push(LockfileEntry {
            package,
            version: version.to_string(),
            local: true,
        });
    }
    entries
}

fn parse_bun_lock_workspaces(workspaces: &serde_json::Map<String, Value>) -> Vec<LockfileEntry> {
    let mut entries = Vec::new();
    for (_path, entry) in workspaces {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        let Some(name) = obj.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(version) = obj.get("version").and_then(Value::as_str) else {
            continue;
        };
        entries.push(LockfileEntry {
            package: name.to_string(),
            version: version.to_string(),
            local: true,
        });
    }
    entries
}

/// Strips JSONC trailing commas before `}` or `]` outside string literals so `bun.lock` parses cleanly.
fn strip_jsonc_trailing_commas(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            out.push(b);
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_string = true;
            out.push(b);
            i += 1;
            continue;
        }
        if b == b',' {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            if matches!(bytes.get(j), Some(b'}' | b']')) {
                i += 1;
                continue;
            }
        }
        out.push(b);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}
