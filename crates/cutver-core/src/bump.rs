pub(crate) mod exec;
/// The release a workspace is about to cut, `pub` so a consumer outside this crate reads a plan as
/// data instead of parsing stdout (#438 S6).
pub mod plan;
mod summary;
#[cfg(test)]
mod tests;
pub mod types;

pub use exec::{
    DoctorDiagnosis, PluginCheckOutcome, doctor, doctor_changelog, doctor_full, run, run_deferred_publish,
    run_for_package, run_promote, run_promote_for_package, run_publish, run_with_first_release,
};
pub use exec::{DoctorFixOutcome, ManifestFix, doctor_fix};
pub use exec::{ManifestSetEntry, ManifestSetOutcome, parse_target_version, set_manifest_versions};
pub use exec::{NotesDrift, UnreferencedBreaking, doctor_notes};
pub use exec::{NotesSyncRequest, NotesSyncSummary, run_notes_sync};
pub use exec::{PublishPluginReceipt, PublishRequest, PublishSummary};
pub use summary::Summary;
pub use types::Change;
pub use types::{BumpLevel, ChangelogDrift, Drift, Error, Touched};
