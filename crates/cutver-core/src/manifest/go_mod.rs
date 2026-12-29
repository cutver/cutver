//! Go module (`go.mod`) workspace adapter (ADR-0017).
//!
//! Go modules do not store their own version in `go.mod`; Git tags are the version authority,
//! while `require` lines in dependent modules are updated atomically during cascade.

use super::{Error, ManifestEditor};
use crate::workspace::{DeclaredDependencies, DeclaredDependency, DependencyKind};
use semver::Version;

const ZERO_PSEUDO_VERSION: &str = "v0.0.0-00010101000000-000000000000";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GoModuleEditor;

impl ManifestEditor for GoModuleEditor {
    fn uses_git_tag_version(&self) -> bool {
        true
    }

    fn read_version(&self, _content: &str) -> Result<Version, Error> {
        Err(Error::FieldNotFound(
            "go.mod derives its version from git tags".to_string(),
        ))
    }

    fn write_version(&self, content: &str, _version: &Version) -> Result<String, Error> {
        Ok(content.to_string())
    }

    fn read_dependencies(&self, content: &str) -> Result<Option<DeclaredDependencies>, Error> {
        let mut package_id = None;
        let mut dependencies = Vec::new();
        let mut in_require_block = false;

        for raw_line in content.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if in_require_block {
                if line == ")" {
                    in_require_block = false;
                    continue;
                }
                if let Some(dep) = parse_require_entry(line) {
                    dependencies.push(dep);
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("module ") {
                let module_path = unquote(rest.trim());
                if !module_path.is_empty() && package_id.is_none() {
                    package_id = Some(module_path.to_string());
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("require") {
                let rest = rest.trim_start();
                if rest.starts_with('(') {
                    if !rest.contains(')') {
                        in_require_block = true;
                    }
                    continue;
                }
                if let Some(dep) = parse_require_entry(rest) {
                    dependencies.push(dep);
                }
            }
        }

        Ok(Some(DeclaredDependencies {
            package_id,
            dependencies,
        }))
    }

    fn write_dependency_requirement(
        &self,
        content: &str,
        dependency: &str,
        kind: DependencyKind,
        current_requirement: &str,
        next_requirement: &str,
    ) -> Result<String, Error> {
        if kind != DependencyKind::Normal {
            return Err(Error::TargetNotFound(format!("{dependency} {current_requirement}")));
        }
        let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };
        let had_trailing_newline = content.ends_with('\n');
        let mut in_require_block = false;
        let mut updated = 0usize;
        let mut out_lines = Vec::new();

        for raw_line in content.lines() {
            let code = strip_comment(raw_line);
            let trimmed = code.trim();
            let mut next_line = raw_line.to_string();

            if in_require_block {
                if trimmed == ")" {
                    in_require_block = false;
                } else if let Some(rewritten) =
                    rewrite_require_line(raw_line, trimmed, dependency, current_requirement, next_requirement)
                {
                    next_line = rewritten;
                    updated += 1;
                }
            } else if let Some(rest) = trimmed.strip_prefix("require") {
                let rest_trimmed = rest.trim_start();
                if rest_trimmed.starts_with('(') {
                    if !rest_trimmed.contains(')') {
                        in_require_block = true;
                    }
                } else if let Some(rewritten) = rewrite_require_line(
                    raw_line,
                    rest_trimmed,
                    dependency,
                    current_requirement,
                    next_requirement,
                ) {
                    next_line = rewritten;
                    updated += 1;
                }
            }
            out_lines.push(next_line);
        }

        if updated == 0 {
            return Err(Error::TargetNotFound(format!(
                "require {dependency} {current_requirement}"
            )));
        }
        let mut rendered = out_lines.join(line_ending);
        if had_trailing_newline {
            rendered.push_str(line_ending);
        }
        Ok(rendered)
    }
}

fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(idx) => &line[..idx],
        None => line,
    }
}

fn unquote(token: &str) -> &str {
    token
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(token)
}

fn parse_require_entry(entry: &str) -> Option<DeclaredDependency> {
    let mut parts = entry.split_whitespace();
    let module_tok = parts.next()?;
    let version_tok = parts.next()?;
    let name = unquote(module_tok).to_string();
    let requirement = if version_tok == ZERO_PSEUDO_VERSION {
        None
    } else {
        Some(version_tok.to_string())
    };
    Some(DeclaredDependency {
        name,
        requirement,
        kind: DependencyKind::Normal,
        optional: false,
        path: None,
    })
}

fn rewrite_require_line(
    raw_line: &str,
    entry: &str,
    dependency: &str,
    current_requirement: &str,
    next_requirement: &str,
) -> Option<String> {
    let mut parts = entry.split_whitespace();
    let module_tok = parts.next()?;
    let version_tok = parts.next()?;
    if unquote(module_tok) != dependency || version_tok != current_requirement {
        return None;
    }
    let code_end = strip_comment(raw_line).len();
    let code = &raw_line[..code_end];
    let mod_pos = code.find(module_tok)?;
    let search_from = mod_pos + module_tok.len();
    let ver_rel = code[search_from..].find(current_requirement)?;
    let ver_start = search_from + ver_rel;
    let ver_end = ver_start + current_requirement.len();
    let mut rewritten = raw_line.to_string();
    rewritten.replace_range(ver_start..ver_end, next_requirement);
    Some(rewritten)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_module_single_and_block_requires_and_skips_zero_pseudo_version() {
        let content = r#"module github.com/acme/repo/app // main module

go 1.23

require github.com/acme/repo/single v0.1.0

require (
	github.com/acme/repo/core v0.2.0 // indirect
	github.com/acme/repo/local v0.0.0-00010101000000-000000000000
	golang.org/x/sync v0.10.0
)
"#;
        let parsed = GoModuleEditor.read_dependencies(content).unwrap().unwrap();
        assert_eq!(parsed.package_id.as_deref(), Some("github.com/acme/repo/app"));
        assert_eq!(parsed.dependencies.len(), 4);
        assert_eq!(
            parsed
                .dependencies
                .iter()
                .find(|d| d.name == "github.com/acme/repo/single")
                .unwrap()
                .requirement
                .as_deref(),
            Some("v0.1.0")
        );
        assert_eq!(
            parsed
                .dependencies
                .iter()
                .find(|d| d.name == "github.com/acme/repo/core")
                .unwrap()
                .requirement
                .as_deref(),
            Some("v0.2.0")
        );
        assert_eq!(
            parsed
                .dependencies
                .iter()
                .find(|d| d.name == "github.com/acme/repo/local")
                .unwrap()
                .requirement,
            None
        );
    }

    #[test]
    fn rewrites_require_preserving_tabs_comments_and_crlf() {
        let content = "module github.com/acme/repo/app\r\n\r\nrequire (\r\n\tgithub.com/acme/repo/core v0.1.0 // indirect\r\n)\r\n";
        let out = GoModuleEditor
            .write_dependency_requirement(
                content,
                "github.com/acme/repo/core",
                DependencyKind::Normal,
                "v0.1.0",
                "v0.2.0",
            )
            .unwrap();
        assert_eq!(
            out,
            "module github.com/acme/repo/app\r\n\r\nrequire (\r\n\tgithub.com/acme/repo/core v0.2.0 // indirect\r\n)\r\n"
        );
    }
}
