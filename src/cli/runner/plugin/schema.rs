//! Runner for `cutver plugin schema`.

/// Prints canonical JSON Schema (Draft 2020-12) for the plugin wire contract to stdout.
pub(super) fn run_schema() -> i32 {
    print!("{}", crate::plugin::schema::contract_schema_json());
    0
}
