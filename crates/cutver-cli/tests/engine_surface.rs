//! The engine boundary: what a consumer of this crate may rely on, what the CLI layer may keep
//! to itself, and what the sibling MCP adapter may not link (ADR-0010).
//!
//! Three layers exist in this workspace:
//!
//! - **Engine** (`crates/cutver-core/src/**`, `crates/cutver-pdk/src/**`, `src/lib.rs`): never
//!   imports `clap`, and reaches `crate::cli` only where `CLI_EDGES` records it (empty today, #438).
//! - **CLI** (`src/main.rs`, `src/cli/**`): owns the argument parser and human/machine rendering.
//! - **MCP** (`crates/cutver-mcp/src/**`, `src/bin/cutver-mcp.rs`, `src/mcp/**`): drives the
//!   installed `cutver` binary through `--json` / `--report` and links neither `cutver-core`,
//!   `crate::cli`, nor `clap` (ADR-0010 Decision #1, #324 S1/P3).
//!
//! Covers S4, S5, S1 (issue #438) and P3 (issue #324).

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn repo_relative(path: &Path) -> String {
    path.strip_prefix(repo_root())
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<String>>()
        .join("/")
}

/// Every `crates/*/src/**/*.rs` file, sorted by path, with its text normalised to `\n`.
fn source_files() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for root in crate_source_roots() {
        collect_sources(&root, &mut found);
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    found
}

/// `crates/*/src`, sorted.
fn crate_source_roots() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(repo_root().join("crates")) else {
        return Vec::new();
    };
    let mut roots: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path().join("src"))
        .filter(|root| root.is_dir())
        .collect();
    roots.sort();
    roots
}

fn collect_sources(dir: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, found);
            continue;
        }
        if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("a source file must be readable, {} failed: {err}", path.display()));
            found.push((repo_relative(&path), text.replace("\r\n", "\n")));
        }
    }
}

/// The three architectural layers governed by this boundary suite (#438, #324 P3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// The CLI parsing surface and its entry point (`src/main.rs`, `src/cli/**`).
    Cli,
    /// The sibling MCP adapter (`crates/cutver-mcp/src/**`, `src/bin/cutver-mcp.rs`, `src/mcp/**`).
    Mcp,
    /// Engine and PDK crates plus the root library re-export (`crates/cutver-core`, `crates/cutver-pdk`, `src/lib.rs`).
    Engine,
}

/// Classifies a repository-relative Rust source path into its architectural layer.
fn layer_of(name: &str) -> Layer {
    if name == "crates/cutver-cli/src/main.rs" || name.starts_with("crates/cutver-cli/src/cli/") {
        Layer::Cli
    } else if name.starts_with("crates/cutver-mcp/src/") {
        Layer::Mcp
    } else {
        Layer::Engine
    }
}

/// Scans an MCP source file's code lines for forbidden imports of the engine, CLI, or parser
/// (ADR-0010 Decision #1, #324 S1).
fn find_mcp_coupling_violations(name: &str, text: &str) -> Vec<String> {
    const FORBIDDEN: [&str; 6] = [
        "cutver_core",
        "use cutver::",
        "crate::cli",
        "crate::bump",
        "use clap",
        "clap::",
    ];
    code_lines(text)
        .enumerate()
        .filter_map(|(number, line)| {
            FORBIDDEN
                .iter()
                .find(|needle| line.contains(**needle))
                .map(|needle| format!("{name}:{} forbids `{needle}`: {line}", number + 1))
        })
        .collect()
}

/// Code lines only. A doc comment that *names* the CLI layer is documentation, not a dependency:
/// `crates/cutver-core/src/plugin/diag.rs` and `crates/cutver-core/src/changelog/render/body.rs` both explain a boundary in prose, and
/// counting prose as coupling would push the next author to delete the explanation.
fn code_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| {
        let code = line.trim_start();
        !(code.starts_with("//") || code.starts_with("/*") || code.starts_with('*'))
    })
}

/// S4 / #324 P3: neither the release engine nor the sibling MCP layer imports `clap`.
/// Today's count is zero, so the allowlist is empty — there is no debt to carry forward.
#[test]
fn no_module_outside_the_cli_layer_imports_clap() {
    let mut offenders: Vec<String> = Vec::new();
    for (name, text) in source_files() {
        if layer_of(&name) == Layer::Cli {
            continue;
        }
        for (number, line) in code_lines(&text).enumerate() {
            if line.contains("use clap") || line.contains("clap::") {
                offenders.push(format!("{name}:{} {line}", number + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "only the CLI layer (`src/main.rs`, `src/cli/`) may import `clap`: `cutver-core` consumers \
         must compile without the argument parser, and `cutver-mcp` drives the installed CLI over \
         `--json` without linking `clap` (ADR-0010). Move parsing to `src/cli/` and pass plain \
         values across the boundary: {offenders:?}"
    );
}

/// #324 S1 / P3 (ADR-0010 Decision #1): the MCP layer is an adapter over the installed `cutver`
/// binary and links neither `cutver-core`, `crate::cli`, nor `clap`.
#[test]
fn the_mcp_layer_links_neither_the_engine_nor_the_cli() {
    let mut offenders = Vec::new();
    for (name, text) in source_files() {
        if layer_of(&name) != Layer::Mcp {
            continue;
        }
        offenders.extend(find_mcp_coupling_violations(&name, &text));
    }
    assert!(
        offenders.is_empty(),
        "`cutver-mcp` must drive the installed `cutver` binary through `--json` / `--report` and \
         link nothing of this repository (ADR-0010 Decision #1): {offenders:?}"
    );
}

#[test]
fn layer_predicate_separates_cli_mcp_and_engine_and_catches_mcp_coupling() {
    assert_eq!(layer_of("crates/cutver-cli/src/main.rs"), Layer::Cli);
    assert_eq!(layer_of("crates/cutver-cli/src/cli/args/release.rs"), Layer::Cli);
    assert_eq!(layer_of("crates/cutver-mcp/src/main.rs"), Layer::Mcp);
    assert_eq!(layer_of("crates/cutver-mcp/src/protocol.rs"), Layer::Mcp);
    assert_eq!(layer_of("crates/cutver-core/src/bump/exec.rs"), Layer::Engine);
    assert_eq!(layer_of("crates/cutver-pdk/src/lib.rs"), Layer::Engine);
    assert_eq!(layer_of("crates/cutver-cli/src/lib.rs"), Layer::Engine);

    let clean_mcp = "// Mentions cutver_core and clap only in a comment.\nfn main() {}\n";
    assert!(find_mcp_coupling_violations("crates/cutver-mcp/src/main.rs", clean_mcp).is_empty());

    let coupled_mcp = "use cutver_core::bump;\nuse clap::Parser;\nuse crate::cli::machine;\n";
    let violations = find_mcp_coupling_violations("crates/cutver-mcp/src/main.rs", coupled_mcp);
    assert_eq!(
        violations.len(),
        3,
        "expected all three forbidden imports to fail: {violations:?}"
    );
}

/// The recorded `crate::cli` edges out of engine code, with the count each file may keep. It is empty,
/// and it may only stay that way: `warnings.rs` was the last edge, and it renders nothing since the
/// deprecation sentence travels to the CLI's own sink instead (#438, S7).
const CLI_EDGES: [(&str, usize); 0] = [];

fn recorded_edge(name: &str) -> Option<usize> {
    CLI_EDGES
        .iter()
        .find(|(pinned, _)| *pinned == name)
        .map(|(_, count)| *count)
}

/// S5: a new edge from the engine into the CLI layer is a design regression, not a style question.
/// The list tightens in both directions: a new file fails, a file that grows fails, and a file that
/// no longer needs its entry fails until the entry is deleted. There is nothing left to grow from:
/// every former edge now takes a value the CLI passes in, and `crates/cutver-core/src/warnings.rs` takes a sink.
#[test]
fn the_domain_layers_reach_into_the_cli_only_where_recorded() {
    let mut crept: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (name, text) in source_files() {
        if layer_of(&name) != Layer::Engine {
            continue;
        }
        let count = code_lines(&text).filter(|line| line.contains("crate::cli")).count();
        if count == 0 {
            continue;
        }
        seen.push(name.clone());
        match recorded_edge(&name) {
            None => crept.push(format!(
                "{name} reaches `crate::cli` {count} time(s) and is not recorded"
            )),
            Some(pinned) if count > pinned => {
                crept.push(format!("{name} was {pinned}, now reaches `crate::cli` {count} time(s)"))
            }
            Some(pinned) if count < pinned => crept.push(format!(
                "{name} now reaches `crate::cli` {count} time(s) instead of {pinned}: lower its entry"
            )),
            Some(_) => {}
        }
    }
    assert!(
        crept.is_empty(),
        "engine code may reach the CLI layer only where `CLI_EDGES` records it, and the count there is \
         a cap that may only shrink. The remedy is to invert the dependency — pass a sink, a theme or a \
         plain value in — never to append to the list: {crept:?}"
    );

    let stale: Vec<&str> = CLI_EDGES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !seen.iter().any(|found| found == name))
        .collect();
    assert!(
        stale.is_empty(),
        "these files no longer reach `crate::cli` and are still recorded; deleting the entry is the \
         point of the ratchet: {stale:?}"
    );
}

/// S1: the machine contract has exactly one home, and it is not the argument parser's directory. A
/// second copy of the version number, or a `cli::json` path left behind after the move, is the drift
/// `docs/internals/machine-contract.md` promises cannot happen.
#[test]
fn the_machine_contract_has_one_home() {
    let contract = repo_root().join("crates/cutver-core/src/contract.rs");
    assert!(
        contract.is_file(),
        "`crates/cutver-core/src/contract.rs` must own `SCHEMA_VERSION` and `Versioned`: the engine, not the CLI layer, \
         is what every JSON surface shares"
    );
    // The legacy path survives as a *forward*, because a published crate may not delete a public
    // path without an additive alternative (Pillar IV.2). A forward is not a second authority: the
    // number is declared once, in `crates/cutver-core/src/contract.rs`, and this file only re-exports it.
    let forward = std::fs::read_to_string(repo_root().join("crates/cutver-cli/src/cli/json.rs")).unwrap_or_default();
    assert!(
        forward.contains("pub use crate::contract::"),
        "`crates/cutver-cli/src/cli/json.rs` may exist only as a forward to `crate::contract`, so the old path keeps \
         working while the engine owns the envelope; it reads {forward:?}"
    );
    assert!(
        !forward.contains("SCHEMA_VERSION: u32"),
        "the legacy path must not declare the version number a second time: one authority, one number"
    );

    let leftovers: Vec<String> = source_files()
        .into_iter()
        .filter(|(name, _)| name != "crates/cutver-cli/src/cli/json.rs")
        .flat_map(|(name, text)| {
            code_lines(&text)
                .filter(|line| line.contains("cli::json"))
                .map(|line| format!("{name}: {line}"))
                .collect::<Vec<String>>()
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "these lines still route the machine contract through the CLI layer; they must read \
         `crate::contract::…`: {leftovers:?}"
    );
}

/// Legacy production direct I/O sites inside `crates/cutver-core/src/` outside `ports/`, `proc.rs`,
/// and `atomic.rs` (ADR-0023 ratchet). Counts may only shrink as modules migrate onto `EnginePorts`.
const DIRECT_IO_EDGES: [(&str, usize); 15] = [
    ("crates/cutver-core/src/bump/exec/transaction.rs", 1),
    ("crates/cutver-core/src/changelog/render/template.rs", 1),
    ("crates/cutver-core/src/config/needs.rs", 1),
    ("crates/cutver-core/src/git/command.rs", 1),
    ("crates/cutver-core/src/git/log/authors.rs", 2),
    ("crates/cutver-core/src/git/ops.rs", 5),
    ("crates/cutver-core/src/git/remote.rs", 2),
    ("crates/cutver-core/src/plugin/cache.rs", 1),
    ("crates/cutver-core/src/plugin/driver.rs", 2),
    ("crates/cutver-core/src/plugin/driver/baseline.rs", 1),
    ("crates/cutver-core/src/plugin/driver/process.rs", 1),
    ("crates/cutver-core/src/plugin/install/apply.rs", 2),
    ("crates/cutver-core/src/plugin/manage/restore.rs", 1),
    ("crates/cutver-core/src/plugin/manage/update.rs", 1),
    ("crates/cutver-core/src/preflight.rs", 1),
];

fn production_direct_io_count(text: &str) -> usize {
    const NEEDLES: [&str; 6] = [
        "std::process::Command",
        "Command::new",
        "std::env::var",
        "env::var",
        "std::fs::write",
        "fs::write",
    ];
    let mut count = 0;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
            continue;
        }
        if NEEDLES.iter().any(|needle| trimmed.contains(needle)) {
            count += 1;
        }
    }
    count
}

fn is_direct_io_governed(name: &str) -> bool {
    name.starts_with("crates/cutver-core/src/")
        && !name.ends_with("/tests.rs")
        && !name.contains("/tests/")
        && !name.ends_with("/tests_support.rs")
        && !name.starts_with("crates/cutver-core/src/ports/")
        && name != "crates/cutver-core/src/ports.rs"
        && name != "crates/cutver-core/src/proc.rs"
        && name != "crates/cutver-core/src/atomic.rs"
}

fn recorded_io_edge(name: &str) -> Option<usize> {
    DIRECT_IO_EDGES
        .iter()
        .find(|(pinned, _)| *pinned == name)
        .map(|(_, count)| *count)
}

/// ADR-0023 direct I/O ratchet: no new `Command::new`, `env::var`, or `fs::write` outside ports.
#[test]
fn cutver_core_direct_io_only_shrinks() {
    let mut crept = Vec::new();
    let mut seen = Vec::new();
    for (name, text) in source_files() {
        if !is_direct_io_governed(&name) {
            continue;
        }
        let count = production_direct_io_count(&text);
        if count == 0 {
            continue;
        }
        seen.push(name.clone());
        match recorded_io_edge(&name) {
            None => crept.push(format!("{name} has {count} direct I/O site(s) and is not recorded")),
            Some(cap) if count > cap => crept.push(format!("{name} grew from {cap} to {count} direct I/O site(s)")),
            Some(cap) if count < cap => crept.push(format!(
                "{name} shrank from {cap} to {count}: lower its DIRECT_IO_EDGES entry"
            )),
            Some(_) => {}
        }
    }
    assert!(
        crept.is_empty(),
        "new direct I/O inside `cutver-core` must go through `ports/` (ADR-0023): {crept:?}"
    );
    let stale: Vec<&str> = DIRECT_IO_EDGES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !seen.iter().any(|found| found == name))
        .collect();
    assert!(
        stale.is_empty(),
        "these files no longer have direct I/O; delete their DIRECT_IO_EDGES entry: {stale:?}"
    );
}
