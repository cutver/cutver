#[deprecated(
    since = "0.23.0",
    note = "read `cutver::contract` instead: the engine owns the envelope, not the CLI layer"
)]
pub use crate::contract::{SCHEMA_VERSION, Versioned};
