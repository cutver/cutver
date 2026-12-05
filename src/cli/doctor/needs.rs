//! The needs half of the diagnosis: one dashboard row per declared `[needs.<phase>]` need (#326 gap 8).
//!
//! These live here rather than inside `doctor.rs` because that file sits under the 400-line ratchet in
//! `tests/source_line_budget.rs`, whose table "can shrink but never grow" — the same reason
//! `plugins.rs` does. `doctor.rs` re-exports what it renders.

use crate::config::Config;
use crate::config::Need;

use super::render_grid_row;

/// Renders one row per declared need: the phase, the kind, the spelling the document wrote and the
/// status this host gives it.
///
/// A document that declares nothing prints nothing, so an undeclared project's dashboard keeps the
/// bytes it had (S8). Each row is a `Need` the human can act on, and the spelling is the one to look
/// up in `cutver.toml` — resolution never rewrites it.
pub fn render_need_rows(out: &mut String, config: &Config, theme: &crate::cli::style::Theme) {
    for need in config.needs.resolve(&config.root_dir) {
        render_grid_row(out, "Need", &format_need_row(&need), theme);
    }
}

/// One need as a dashboard row: `phase kind "spelling" -> applied|unmet`.
fn format_need_row(need: &Need) -> String {
    format!(
        "{} {} \"{}\" -> {}",
        need.phase,
        need.kind.as_str(),
        need.name,
        need.status.as_str()
    )
}
