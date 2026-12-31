//! `cutver workspace list|graph|affected`: read-only monorepo inspection (ADR-0023).

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

use serde::Serialize;

use crate::cli::args::WorkspaceCommands;
use crate::cli::machine::FailureCode;
use crate::cli::path::relativize_path;
use crate::config::{Config, VersioningMode};
use crate::contract::Versioned;
use crate::git;
use crate::workspace::{self, WorkspaceDiagnostics};

use super::dispatch::print_error;

#[derive(Serialize)]
struct MemberDoc {
    id: String,
    path: String,
    version: String,
    versioning: String,
    primary: bool,
}

#[derive(Serialize)]
struct ListDoc {
    members: Vec<MemberDoc>,
}

#[derive(Serialize)]
struct EdgeDoc {
    from: String,
    to: String,
    kind: String,
    requirement: Option<String>,
}

#[derive(Serialize)]
struct GraphDoc {
    members: Vec<MemberDoc>,
    edges: Vec<EdgeDoc>,
    blockers: Vec<String>,
    warnings: Vec<String>,
}

#[derive(Serialize)]
struct AffectedDoc {
    from: Option<String>,
    to: String,
    directly_affected: Vec<String>,
    affected: Vec<String>,
}

pub fn run_workspace(config: &Config, command: WorkspaceCommands) -> i32 {
    let diag = match workspace::inspect_workspace(config, None) {
        Ok(diag) => diag,
        Err(err) => {
            print_error(FailureCode::Doctor, err);
            return 1;
        }
    };
    match command {
        WorkspaceCommands::List { json } => emit_list(config, &diag, json),
        WorkspaceCommands::Graph { json } => emit_graph(config, &diag, json),
        WorkspaceCommands::Affected { from, to, json } => emit_affected(config, &diag, from, to, json),
    }
}

fn build_members(config: &Config, diag: &WorkspaceDiagnostics) -> Vec<MemberDoc> {
    let primary_path = config
        .primary_manifest()
        .map(|m| relativize_path(m.path.as_str(), Some(&config.root_dir)));
    diag.graph
        .packages
        .iter()
        .map(|pkg| {
            let rel = relativize_path(&pkg.manifest_path, Some(&config.root_dir));
            MemberDoc {
                id: pkg.id.clone(),
                primary: primary_path.as_deref() == Some(rel.as_str()),
                path: rel,
                version: pkg.version.to_string(),
                versioning: match pkg.versioning {
                    VersioningMode::Lockstep => "lockstep",
                    VersioningMode::Independent => "independent",
                }
                .to_string(),
            }
        })
        .collect()
}

fn emit_list(config: &Config, diag: &WorkspaceDiagnostics, json: bool) -> i32 {
    let members = build_members(config, diag);
    if json {
        return print_json(ListDoc { members });
    }
    if members.is_empty() {
        println!("no workspace packages discovered");
        return 0;
    }
    for member in &members {
        let mark = if member.primary { " (primary)" } else { "" };
        println!(
            "{} {} [{}] {}{mark}",
            member.id, member.version, member.versioning, member.path
        );
    }
    0
}

fn emit_graph(config: &Config, diag: &WorkspaceDiagnostics, json: bool) -> i32 {
    let members = build_members(config, diag);
    let edges: Vec<EdgeDoc> = diag
        .graph
        .edges
        .iter()
        .map(|e| EdgeDoc {
            from: e.from.clone(),
            to: e.to.clone(),
            kind: e.kind.as_str().to_string(),
            requirement: e.requirement.clone(),
        })
        .collect();
    let blockers = diag.blocker_lines();
    let warnings = diag.warnings();
    if json {
        return print_json(GraphDoc {
            members,
            edges,
            blockers,
            warnings,
        });
    }
    for edge in &edges {
        let req = edge.requirement.as_deref().unwrap_or("*");
        println!("{} -> {} ({}, {})", edge.from, edge.to, edge.kind, req);
    }
    for warning in &warnings {
        println!("warning: {warning}");
    }
    for blocker in &blockers {
        println!("blocker: {blocker}");
    }
    0
}

fn emit_affected(
    config: &Config,
    diag: &WorkspaceDiagnostics,
    from: Option<String>,
    to: Option<String>,
    json: bool,
) -> i32 {
    let to_ref = to.unwrap_or_else(|| "HEAD".to_string());
    let from_ref = match from {
        Some(value) => Some(value),
        None => match git::latest_tag(&config.root_dir, Some(&config.git.tag_prefix)) {
            Ok(tag) => tag,
            Err(err) => {
                print_error(FailureCode::Doctor, err);
                return 1;
            }
        },
    };
    let pkg_refs: Vec<(&str, &Path)> = diag
        .graph
        .packages
        .iter()
        .map(|p| (p.id.as_str(), Path::new(p.manifest_path.as_str())))
        .collect();
    let selection = match git::commits_by_package(&config.root_dir, from_ref.as_deref(), &to_ref, &pkg_refs) {
        Ok(sel) => sel,
        Err(err) => {
            print_error(FailureCode::Doctor, err);
            return 1;
        }
    };
    let direct: Vec<String> = selection
        .packages
        .into_iter()
        .filter(|pkg| !pkg.commits.is_empty())
        .map(|pkg| pkg.package)
        .collect();
    let affected = expand_reverse_dependents(diag, &direct);
    if json {
        return print_json(AffectedDoc {
            from: from_ref,
            to: to_ref,
            directly_affected: direct,
            affected,
        });
    }
    for name in &affected {
        println!("{name}");
    }
    0
}

fn expand_reverse_dependents(diag: &WorkspaceDiagnostics, direct: &[String]) -> Vec<String> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for pkg in direct {
        if visited.insert(pkg.clone()) {
            queue.push_back(pkg.clone());
        }
    }
    while let Some(current) = queue.pop_front() {
        for edge in diag.graph.reverse_dependents_of(&current) {
            if visited.insert(edge.from.clone()) {
                queue.push_back(edge.from.clone());
            }
        }
    }
    visited.into_iter().collect()
}

fn print_json<T: Serialize>(doc: T) -> i32 {
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Doctor, format!("failed to render workspace JSON: {err}"));
            1
        }
    }
}
