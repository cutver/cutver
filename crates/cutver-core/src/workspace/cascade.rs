//! Pure in-memory dependency cascade planning over a [`WorkspaceGraph`] (ADR-0017 Phase 2).

use std::collections::BTreeMap;

use semver::{Version, VersionReq};
use thiserror::Error;

use super::model::{DependencyKind, WorkspaceGraph};

/// One surgical dependency requirement rewrite computed for a reverse dependent.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CascadeUpdate {
    pub from_manifest: String,
    pub kind: DependencyKind,
    pub to_package: String,
    pub current_requirement: String,
    pub next_requirement: String,
    pub from_package: String,
}

/// Failure returned when a dependency requirement cannot be updated deterministically.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CascadeError {
    #[error(
        "cannot cascade '{to_package}' to {next_version} for dependent '{from_package}'\n  Where: {from_manifest} declares '{to_package}' with requirement '{requirement}'\n  Fix: update '{requirement}' in '{from_manifest}' manually (compound or open ranges that exclude {next_version} are not rewritten automatically). Nothing was written."
    )]
    UnsatisfiedCompoundRequirement {
        from_package: String,
        from_manifest: String,
        to_package: String,
        requirement: String,
        next_version: String,
    },
}

/// Computes deterministic, operator-preserving dependency requirement updates in memory.
///
/// Iterates the graph edges once so `Dev`-only cycles terminate cleanly without recursion.
pub fn plan_cascade(
    graph: &WorkspaceGraph,
    bumped: &BTreeMap<String, Version>,
) -> Result<Vec<CascadeUpdate>, CascadeError> {
    if bumped.is_empty() {
        return Ok(Vec::new());
    }
    let mut updates = Vec::new();
    for edge in &graph.edges {
        let Some(next_version) = bumped.get(&edge.to) else {
            continue;
        };
        let Some(current_req) = edge.requirement.as_deref() else {
            continue;
        };
        if edge.kind == DependencyKind::Dev
            && edge.optional
            && VersionReq::parse(current_req).is_ok_and(|req| req.matches(next_version))
        {
            continue;
        }
        let Some(next_req) = compute_next_requirement(current_req, next_version).map_err(|_| {
            CascadeError::UnsatisfiedCompoundRequirement {
                from_package: edge.from.clone(),
                from_manifest: edge.from_manifest.clone(),
                to_package: edge.to.clone(),
                requirement: current_req.to_string(),
                next_version: next_version.to_string(),
            }
        })?
        else {
            continue;
        };
        updates.push(CascadeUpdate {
            from_manifest: edge.from_manifest.clone(),
            kind: edge.kind,
            to_package: edge.to.clone(),
            current_requirement: current_req.to_string(),
            next_requirement: next_req,
            from_package: edge.from.clone(),
        });
    }
    updates.sort();
    updates.dedup();
    Ok(updates)
}

fn compute_next_requirement(current: &str, next_version: &Version) -> Result<Option<String>, ()> {
    let trimmed = current.trim();
    if is_compound_or_wildcard(trimmed) {
        return check_satisfied_only(trimmed, next_version);
    }
    let (prefix, version_part) = split_simple_operator(trimmed);
    if Version::parse(version_part).is_ok() {
        let candidate = format!("{prefix}{next_version}");
        return Ok((candidate != trimmed).then_some(candidate));
    }
    if is_partial_semver(version_part) && prefix != "=" {
        if VersionReq::parse(trimmed).is_ok_and(|req| req.matches(next_version)) {
            return Ok(None);
        }
        let dots = version_part.matches('.').count();
        let candidate = match dots {
            0 => format!("{prefix}{}", next_version.major),
            _ => format!("{prefix}{}.{}", next_version.major, next_version.minor),
        };
        return Ok((candidate != trimmed).then_some(candidate));
    }
    check_satisfied_only(trimmed, next_version)
}

fn is_compound_or_wildcard(req: &str) -> bool {
    req.contains(',')
        || req.contains(char::is_whitespace)
        || req == "*"
        || req.starts_with(">=")
        || req.starts_with("<=")
        || req.starts_with('>')
        || req.starts_with('<')
}

fn split_simple_operator(req: &str) -> (&str, &str) {
    for op in ["^", "~", "="] {
        if let Some(rest) = req.strip_prefix(op) {
            return (op, rest);
        }
    }
    ("", req)
}

fn is_partial_semver(part: &str) -> bool {
    let segments: Vec<&str> = part.split('.').collect();
    matches!(segments.len(), 1 | 2)
        && segments
            .iter()
            .all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()))
}

fn check_satisfied_only(req_str: &str, next_version: &Version) -> Result<Option<String>, ()> {
    let parsed = VersionReq::parse(req_str).map_err(|_| ())?;
    if parsed.matches(next_version) {
        return Ok(None);
    }
    Err(())
}
