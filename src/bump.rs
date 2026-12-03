mod exec;
/// The release a workspace is about to cut, `pub` so a consumer outside this crate reads a plan as
/// data instead of parsing stdout (#438 S6).
pub mod plan;
#[cfg(test)]
mod tests;
pub mod types;

pub use exec::{NotesDrift, UnreferencedBreaking, doctor_notes};
pub use exec::{PublishRequest, PublishSummary};
pub use exec::{doctor, doctor_changelog, run, run_deferred_publish, run_publish, run_with_first_release};
pub use types::Change;
pub use types::{BumpLevel, ChangelogDrift, Drift, Error, Summary, Touched};
