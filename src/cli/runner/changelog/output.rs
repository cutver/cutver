//! What `changelog latest` and `changelog show` print once the entry is resolved.
//!
//! Three formats, one entry point: the JSON object, the rendered template and the markdown read. Each
//! failure is reported on the channel the invocation asked for and answers `1`, so neither caller has
//! to repeat the reporting. Split out of `changelog.rs` for the line ceiling; the behaviour is unmoved.

use std::path::Path;

use crate::changelog::ReleaseContext;
use crate::cli::changelog::{self, ChangelogFormat};
use crate::cli::machine::FailureCode;
use crate::cli::style::Theme;
use crate::warnings::WarningSink;

use super::super::changelog_context::load_template_file;
use super::super::dispatch::print_error;

pub fn execute_changelog_output(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    format: ChangelogFormat,
    context_supplier: impl FnOnce() -> Result<ReleaseContext, i32>,
    markdown_supplier: impl FnOnce(bool) -> Result<String, crate::changelog::Error>,
) -> i32 {
    match format {
        ChangelogFormat::Json => {
            let ctx = match context_supplier() {
                Ok(c) => c,
                Err(code) => return code,
            };
            if let Err(e) = changelog::print_release_context_json(&ctx) {
                print_error(FailureCode::Changelog, e);
                return 1;
            }
            0
        }
        ChangelogFormat::Template(ref t_path) => {
            let template_str = match load_template_file(warnings, root, config_override, t_path) {
                Ok(s) => s,
                Err(e) => {
                    print_error(FailureCode::Changelog, e);
                    return 1;
                }
            };
            let ctx = match context_supplier() {
                Ok(c) => c,
                Err(code) => return code,
            };
            match crate::changelog::render_template(&template_str, &ctx) {
                Ok(rendered) => {
                    changelog::print_changelog_output(&rendered, &Theme::stdout());
                    0
                }
                Err(e) => {
                    print_error(FailureCode::Changelog, e);
                    1
                }
            }
        }
        ChangelogFormat::Markdown { include_header } => match markdown_supplier(include_header) {
            Ok(output) => {
                changelog::print_changelog_output(&output, &Theme::stdout());
                0
            }
            Err(e) => {
                print_error(FailureCode::Changelog, e);
                1
            }
        },
    }
}
