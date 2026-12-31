//! Fails closed if `contracts/generated/*` drifts from `cutver-core::contract` (ADR-0024).

use std::fs;
use std::path::PathBuf;

use cutver_core::contract::{ERROR_CATALOG, OPERATION_CATALOG, SCHEMA_VERSION, machine_contract_schema};
use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn read_generated(name: &str) -> String {
    let path = repo_root().join("contracts/generated").join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("missing generated contract {}: {err}", path.display()))
        .replace("\r\n", "\n")
}

#[test]
fn generated_operations_json_matches_core_catalog() {
    let text = read_generated("cutver-operations.json");
    let doc: Value = serde_json::from_str(&text).expect("valid operations JSON");
    assert_eq!(doc["schemaVersion"], SCHEMA_VERSION);

    let expected_ops = serde_json::to_value(OPERATION_CATALOG).expect("serialize ops");
    let expected_errs = serde_json::to_value(ERROR_CATALOG).expect("serialize errs");
    assert_eq!(doc["operations"], expected_ops);
    assert_eq!(doc["errors"], expected_errs);
}

#[test]
fn generated_machine_schema_matches_core_schema_builder() {
    let text = read_generated("cutver-machine-contract.schema.json");
    let actual: Value = serde_json::from_str(&text).expect("valid schema JSON");
    assert_eq!(actual, machine_contract_schema());
}

#[test]
fn generated_typescript_contract_contains_every_operation_and_error() {
    let ts = read_generated("cutver-contract.ts");
    assert!(ts.contains(&format!("export const SCHEMA_VERSION = {SCHEMA_VERSION} as const;")));
    for op in OPERATION_CATALOG {
        assert!(
            ts.contains(&format!("\"{}\"", op.id)),
            "TypeScript contract missing operation id `{}`",
            op.id
        );
    }
    for err in ERROR_CATALOG {
        assert!(
            ts.contains(&format!("\"{}\"", err.code)),
            "TypeScript contract missing error code `{}`",
            err.code
        );
    }
    assert!(ts.contains("export interface CutverTransport"));
}
