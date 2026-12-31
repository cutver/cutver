//! Deterministic contract artifact generator and drift checker (ADR-0024).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use cutver_core::contract::{ERROR_CATALOG, OPERATION_CATALOG, SCHEMA_VERSION, machine_contract_schema};
use serde_json::{Value, json};

use crate::typescript;

const OUTPUT_DIR: &str = "contracts/generated";

/// Writes or byte-checks every generated contract file under `contracts/generated/`.
pub fn run(repo_root: &Path, check_only: bool) -> Result<(), String> {
    let out_dir = repo_root.join(OUTPUT_DIR);
    let artifacts = build_artifacts()?;

    if check_only {
        return check_artifacts(&out_dir, &artifacts);
    }
    fs::create_dir_all(&out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    for (filename, content) in artifacts {
        let path = out_dir.join(filename);
        fs::write(&path, content).map_err(|e| format!("write {}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn check_artifacts(out_dir: &Path, artifacts: &[(&str, String)]) -> Result<(), String> {
    let mut drifted = Vec::new();
    for (filename, expected) in artifacts {
        let path: PathBuf = out_dir.join(filename);
        let actual = fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n"));
        match actual {
            Ok(text) if text == *expected => {}
            Ok(_) => drifted.push(format!("{filename} is out of date")),
            Err(err) => drifted.push(format!("{filename} missing or unreadable: {err}")),
        }
    }
    if drifted.is_empty() {
        return Ok(());
    }
    Err(format!(
        "generated contracts drifted ({}); run `cargo run --locked -p xtask -- codegen`",
        drifted.join(", ")
    ))
}

fn build_artifacts() -> Result<Vec<(&'static str, String)>, String> {
    let operations_json = render_json(&operations_document())?;
    let machine_schema = render_json(&machine_contract_schema())?;
    let ts_contract = typescript::render();
    Ok(vec![
        ("cutver-operations.json", operations_json),
        ("cutver-machine-contract.schema.json", machine_schema),
        ("cutver-contract.ts", ts_contract),
    ])
}

fn render_json(value: &Value) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(value).map_err(|e| format!("serialize JSON: {e}"))?;
    text.push('\n');
    Ok(text)
}

fn operations_document() -> Value {
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "operations": OPERATION_CATALOG,
        "errors": ERROR_CATALOG,
    })
}
