pub(crate) mod cascade;
mod changelog;
mod command;
mod doctor;
mod doctor_fix;
mod guard;
mod hooks;
mod manifest;
pub(crate) mod manifest_set;
pub(crate) mod needs;
mod notes;
mod notes_sync;
pub(crate) mod package;
mod pipeline;
mod publish;
mod transaction;

#[cfg(test)]
mod tests;

// `crate::bump::plan` is declared in `crates/cutver-core/src/bump.rs`, a sibling of this module, so the submodules
// above are private to it and cannot be named from there. These re-exports widen the visibility of
// exactly what the extracted computation reuses — the pipeline and the plan reader call the same
// functions, which is what keeps one authority instead of two descriptions of the release.
pub(crate) use changelog::{ChangelogPlan, ChangelogPlanParams, assemble_scope, prepare_changelog, preview_notes};
pub(crate) use command::format_command;
pub(crate) use guard::{TagCollision, build_context, bump_level_name, find_tag_collision, validate_tag_name};
pub(crate) use manifest::{compute, current_source, read_effective_manifest};

#[allow(unused_imports)]
pub(crate) use command::{is_known_lockfile, run_publish_command};
pub use doctor::{DoctorDiagnosis, PluginCheckOutcome, doctor, doctor_changelog, doctor_full};
pub use doctor_fix::{DoctorFixOutcome, ManifestFix, doctor_fix};
pub use manifest_set::{ManifestSetEntry, ManifestSetOutcome, parse_target_version, set_manifest_versions};
pub use notes::{NotesDrift, UnreferencedBreaking, doctor_notes};
pub use notes_sync::{NotesSyncRequest, NotesSyncSummary, run_notes_sync};
pub use pipeline::{
    run, run_deferred_publish, run_for_package, run_promote, run_promote_for_package, run_with_first_release,
};
pub use publish::{PublishPluginReceipt, PublishRequest, PublishSummary, run_publish};
#[allow(unused_imports)]
pub use transaction::MutationTransaction;
