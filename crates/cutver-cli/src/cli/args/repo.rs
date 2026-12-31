//! Clap shapes for `cutver repo`: the verb that reaches outside the workspace (ADR-0008, S2).
//!
//! `open` resolves the repository remote, a release or a tag comparison to a URL. It moved here with
//! its target and its two flags unchanged, and it keeps the `--dry-run` visible alias of `--print-url`
//! so a script that asks a scriptable question keeps asking it the same way.

use clap::Subcommand;

#[derive(Subcommand, Debug)]
pub enum RepoCommands {
    /// Open repository releases, tags, or comparisons in the browser
    Open {
        /// Optional target release version, compare range (e.g. '0.9.1', 'v1.0.0...v1.1.0', or 'compare')
        #[arg(value_name = "TARGET")]
        target: Option<String>,
        /// Print the resolved URL to stdout instead of launching a browser
        #[arg(long, visible_alias = "dry-run")]
        print_url: bool,
        /// Explicit browser or command to launch
        #[arg(long, value_name = "BROWSER")]
        browser: Option<String>,
    },
    /// Report repository metadata (root, branch, HEAD, remote URL, cleanliness, latest tag)
    Info {
        /// Print repository metadata as one JSON object on stdout
        #[arg(long)]
        json: bool,
    },
}
