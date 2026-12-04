//! The engine boundary: what a consumer of this crate may rely on, and what the CLI layer may keep
//! to itself.
//!
//! Two claims were true before this file existed and **nothing enforced them** — the shape of defect
//! this repository has already paid for once (`permissions.env`, #300: a rule declared and never
//! executed). They are recorded here so they can only tighten:
//!
//! - the engine never imports `clap`, so a sibling binary can depend on the library without dragging
//!   the argument parser in;
//! - the domain layers reach into `crate::cli` only where a low-level writer needs the theme or the
//!   annotation channel, and that list may only shrink. It is **empty** today: the last entry was the
//!   deprecation channel, which now renders through a per-invocation sink the CLI builds instead
//!   (#438, S7).
//!
//! Covers S4, S5 and S1 (issue #438).

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo_relative(path: &Path) -> String {
    path.strip_prefix(repo_root())
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<String>>()
        .join("/")
}

/// Every `src/**/*.rs` and `crates/*/src/**/*.rs` file, sorted by path, with its text normalised to
/// `\n`. The crate roots are walked for the same reason the ceiling walks them: the engine lives in
/// `crates/cutver-core` now, and a ratchet that stops at `src/` would keep passing while never
/// reading the code it is about.
fn source_files() -> Vec<(String, String)> {
    let mut found = Vec::new();
    collect_sources(&repo_root().join("src"), &mut found);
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

/// The CLI layer is the parsing surface, `main.rs` is its entry point, and neither is engine code.
fn is_cli_layer(name: &str) -> bool {
    name == "src/main.rs" || name.starts_with("src/cli/")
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

/// S4: the engine compiles without the argument parser. Today's count is zero, which is why the
/// allowlist is empty — there is no debt to carry forward.
#[test]
fn no_module_outside_the_cli_layer_imports_clap() {
    let mut offenders: Vec<String> = Vec::new();
    for (name, text) in source_files() {
        if is_cli_layer(&name) {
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
        "the release engine must not import `clap`: a sibling binary (`cutver-mcp`, a distribution \
         sink host) depends on this library and would inherit the argument parser for nothing. Move \
         the parsing to `src/cli/` and pass plain values across the boundary: {offenders:?}"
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
        if is_cli_layer(&name) {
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
    let forward = std::fs::read_to_string(repo_root().join("src/cli/json.rs")).unwrap_or_default();
    assert!(
        forward.contains("pub use crate::contract::"),
        "`src/cli/json.rs` may exist only as a forward to `crate::contract`, so the old path keeps \
         working while the engine owns the envelope; it reads {forward:?}"
    );
    assert!(
        !forward.contains("SCHEMA_VERSION: u32"),
        "the legacy path must not declare the version number a second time: one authority, one number"
    );

    let leftovers: Vec<String> = source_files()
        .into_iter()
        .filter(|(name, _)| name != "src/cli/json.rs")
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
