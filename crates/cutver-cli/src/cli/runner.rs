pub mod bump;
pub mod changelog;
pub mod changelog_context;
pub mod changelog_render;
pub mod completions;
pub mod config_ops;
pub mod dispatch;
pub mod doctor;
pub mod doctor_fix;
pub mod external;
pub mod gate;
pub mod init;
pub mod loading;
pub mod manifest;
pub mod notes_sync;
pub mod open;
pub mod plan;
pub mod plugin;
pub mod publish;
pub mod release_ops;
pub mod release_verify;
pub mod repo_info;
pub mod workspace;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

/// The date a release stamps, read once at the boundary and threaded into the engine as a value.
///
/// The engine takes it as a parameter instead of reading the clock where it renders (#288 S2): a
/// release's bytes are then a function of its inputs, so a test asserts the date it supplied by
/// equality instead of matching a plausible `YYYY-MM-DD` in whatever the clock happened to say. This
/// is the only place a release run reads the wall clock.
pub(crate) fn release_date() -> String {
    crate::changelog::format_date(std::time::SystemTime::now())
}

#[allow(unused_imports)]
pub use bump::{
    BumpOutput, ReportError, print_bump_summary, print_summary, render_summary_json, run_bump, write_report,
};
#[allow(unused_imports)]
pub use changelog::{
    ReleaseTargetInfo, execute_changelog_output, extract_heading_date, find_raw_heading_version, load_template_file,
    read_file_content, resolve_changelog_context, resolve_latest_target_info, resolve_release_tag_and_prefix,
    resolve_show_target_info, run_changelog, run_changelog_latest, run_changelog_show,
};
#[allow(unused_imports)]
pub use dispatch::{print_error, run};
#[allow(unused_imports)]
pub use doctor::run_doctor;
#[allow(unused_imports)]
pub use external::{run_external, run_external_with_path};
#[allow(unused_imports)]
pub use gate::run_gate;
#[allow(unused_imports)]
pub use loading::{load_config, resolve_changelog_path};
#[allow(unused_imports)]
pub use manifest::run_manifest;
#[allow(unused_imports)]
pub use open::run_open;
#[allow(unused_imports)]
pub(crate) use plan::{render_plan_json, run_plan};
#[allow(unused_imports)]
pub use plugin::run_plugin;
#[allow(unused_imports)]
pub use publish::{print_publish_summary, render_publish_plan, run_publish};
#[allow(unused_imports)]
pub use workspace::run_workspace;
