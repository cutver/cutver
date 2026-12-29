//! Multi-ecosystem version requirement matching and cascade rewriting (ADR-0017).
//!
//! Pure, zero-I/O helpers supporting Cargo/npm SemVer (`^`, `~`, `=`, bare, ranges),
//! pnpm/bun/yarn `workspace:` protocol, Python PEP 440 (`==`, `~=`, `!=`, comma ranges),
//! and Go module `v<semver>` pins.

use semver::{Version, VersionReq};

/// Returns `true` when `raw` is a valid scoped npm package name (`@scope/pkg`).
pub(crate) fn is_valid_scoped_npm_name(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix('@') else {
        return false;
    };
    let Some((scope, name)) = rest.split_once('/') else {
        return false;
    };
    !scope.is_empty()
        && !name.is_empty()
        && !name.contains('/')
        && !matches!(scope, "." | "..")
        && !matches!(name, "." | "..")
}

/// Canonicalizes package identifiers across casing and PEP 503 separators (`[-_.]+` -> `-`).
pub fn normalize_pkg_alias(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_sep = false;
    for ch in name.chars() {
        if matches!(ch, '-' | '_' | '.') {
            if !prev_sep && !out.is_empty() {
                out.push('-');
                prev_sep = true;
            }
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    out
}

/// Evaluates whether `requirement` accepts `target` across supported ecosystem syntaxes.
///
/// Returns `Err(())` when the requirement string cannot be parsed cleanly.
pub(super) fn requirement_matches(requirement: &str, target: &Version) -> Result<bool, ()> {
    let trimmed = requirement.trim();
    if trimmed.is_empty() {
        return Err(());
    }
    if let Some(inner) = trimmed.strip_prefix("workspace:") {
        let inner = inner.trim();
        if matches!(inner, "*" | "^" | "~") {
            return Ok(true);
        }
        return requirement_matches(inner, target);
    }
    if trimmed == "*" {
        return Ok(true);
    }
    if trimmed.contains(',') {
        for clause in trimmed.split(',') {
            if !clause_matches(clause.trim(), target)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    clause_matches(trimmed, target)
}

/// Computes the next requirement string after a dependency moves to `next_version`.
///
/// Returns:
/// - `Ok(None)` when the requirement stays satisfied without editing (e.g., `workspace:*`,
///   already-matching compound ranges, or unchanged values).
/// - `Ok(Some(next))` when a simple pinned operator can be rewritten surgically.
/// - `Err(())` when a compound/complex range excludes `next_version` (fail closed).
pub(super) fn compute_next_requirement(current: &str, next_version: &Version) -> Result<Option<String>, ()> {
    let trimmed = current.trim();
    if let Some(inner) = trimmed.strip_prefix("workspace:") {
        let inner = inner.trim();
        if matches!(inner, "*" | "^" | "~") {
            return Ok(None);
        }
        return compute_next_requirement(inner, next_version).map(|opt| opt.map(|next| format!("workspace:{next}")));
    }
    if is_compound_or_wildcard(trimmed) {
        return check_satisfied_only(trimmed, next_version);
    }
    let (prefix, version_part) = split_simple_operator(trimmed);
    if Version::parse(version_part).is_ok() {
        let candidate = format!("{prefix}{next_version}");
        return Ok((candidate != trimmed).then_some(candidate));
    }
    if is_partial_semver(version_part) && !matches!(prefix, "=" | "==") {
        if clause_matches(trimmed, next_version).unwrap_or(false) {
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

fn clause_matches(clause: &str, target: &Version) -> Result<bool, ()> {
    if clause.is_empty() {
        return Err(());
    }
    if let Some(rest) = clause.strip_prefix("==") {
        let ver = Version::parse(rest.trim()).map_err(|_| ())?;
        return Ok(*target == ver);
    }
    if let Some(rest) = clause.strip_prefix("!=") {
        let ver = Version::parse(rest.trim()).map_err(|_| ())?;
        return Ok(*target != ver);
    }
    if let Some(rest) = clause.strip_prefix("~=") {
        return compatible_pep440_matches(rest.trim(), target);
    }
    if let Some(rest) = clause.strip_prefix('v')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        let ver = Version::parse(rest).map_err(|_| ())?;
        return Ok(*target == ver);
    }
    if let Some(rest) = clause.strip_prefix(">=") {
        return compare_version_or_partial(rest.trim(), target, |ord| ord.is_ge());
    }
    if let Some(rest) = clause.strip_prefix("<=") {
        return compare_version_or_partial(rest.trim(), target, |ord| ord.is_le());
    }
    if let Some(rest) = clause.strip_prefix('>') {
        return compare_version_or_partial(rest.trim(), target, |ord| ord.is_gt());
    }
    if let Some(rest) = clause.strip_prefix('<') {
        return compare_version_or_partial(rest.trim(), target, |ord| ord.is_lt());
    }
    let parsed = VersionReq::parse(clause).map_err(|_| ())?;
    Ok(parsed.matches(target))
}

fn compatible_pep440_matches(spec: &str, target: &Version) -> Result<bool, ()> {
    if let Ok(min) = Version::parse(spec) {
        let upper = Version::new(min.major, min.minor + 1, 0);
        return Ok(*target >= min && *target < upper);
    }
    let parts: Vec<&str> = spec.split('.').collect();
    if parts.len() == 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        let major: u64 = parts[0].parse().map_err(|_| ())?;
        let minor: u64 = parts[1].parse().map_err(|_| ())?;
        let min = Version::new(major, minor, 0);
        let upper = Version::new(major + 1, 0, 0);
        return Ok(*target >= min && *target < upper);
    }
    Err(())
}

fn compare_version_or_partial(
    spec: &str,
    target: &Version,
    pred: impl Fn(std::cmp::Ordering) -> bool,
) -> Result<bool, ()> {
    if let Ok(ver) = Version::parse(spec) {
        return Ok(pred(target.cmp(&ver)));
    }
    let parts: Vec<&str> = spec.split('.').collect();
    if matches!(parts.len(), 1 | 2)
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        let major: u64 = parts[0].parse().map_err(|_| ())?;
        let minor: u64 = if parts.len() == 2 {
            parts[1].parse().map_err(|_| ())?
        } else {
            0
        };
        let ver = Version::new(major, minor, 0);
        return Ok(pred(target.cmp(&ver)));
    }
    Err(())
}

fn is_compound_or_wildcard(req: &str) -> bool {
    req.contains(',')
        || req.contains(char::is_whitespace)
        || req == "*"
        || req.starts_with(">=")
        || req.starts_with("<=")
        || req.starts_with("!=")
        || req.starts_with('>')
        || req.starts_with('<')
}

fn split_simple_operator(req: &str) -> (&str, &str) {
    for op in ["==", "~=", "^", "~", "="] {
        if let Some(rest) = req.strip_prefix(op) {
            return (op, rest);
        }
    }
    if let Some(rest) = req.strip_prefix('v')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return ("v", rest);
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
    if requirement_matches(req_str, next_version)? {
        return Ok(None);
    }
    Err(())
}
