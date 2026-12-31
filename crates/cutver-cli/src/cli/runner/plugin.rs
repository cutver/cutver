//! Runner for `cutver plugin list` and `cutver plugin remove`.
//!
//! The subcommand is declared in every build; a build without the `plugins`
//! feature fails closed with an actionable message instead of silently falling
//! through to the `cutver-plugin` external subcommand (decision D12).

use std::path::{Path, PathBuf};

use crate::cli::args::PluginCommands;
use crate::cli::machine::FailureCode;
use crate::warnings::WarningSink;

#[cfg(feature = "plugins")]
mod add;
#[cfg(feature = "plugins")]
mod info;
#[cfg(feature = "plugins")]
mod restore;
#[cfg(feature = "plugins")]
mod schema;
#[cfg(feature = "plugins")]
mod search;
#[cfg(feature = "plugins")]
mod update;
#[cfg(feature = "plugins")]
mod verify;

#[cfg(feature = "plugins")]
use crate::cli::style::Theme;
#[cfg(feature = "plugins")]
use crate::plugin::PluginCacheRoot;
#[cfg(feature = "plugins")]
use crate::plugin::manage::{self, ArtifactOutcome, DigestState, PluginStatus, RemoveOutcome};
#[cfg(feature = "plugins")]
use crate::plugin::types::PluginName;

#[cfg(feature = "plugins")]
use super::dispatch::print_error;
#[cfg(feature = "plugins")]
use super::loading::{load_config, load_config_with_path};

/// Dispatches `cutver plugin` in a plugin-enabled build.
#[cfg(feature = "plugins")]
pub fn run_plugin(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    command: PluginCommands,
) -> i32 {
    match command {
        PluginCommands::List { json } => run_list(warnings, root, config_override, json),
        PluginCommands::Add(args) => add::run_add(warnings, root, config_override, &args),
        PluginCommands::Restore(args) => restore::run_restore(warnings, root, config_override, &args),
        PluginCommands::Update(args) => update::run_update(warnings, root, config_override, &args),
        PluginCommands::Info(args) => info::run_info(&args),
        PluginCommands::Search(args) => search::run_search(&args),
        PluginCommands::Schema => schema::run_schema(),
        PluginCommands::Verify { json } => verify::run_verify(warnings, root, config_override, json),
        PluginCommands::Check { json } => verify::run_check(warnings, root, config_override, json),
        PluginCommands::Remove { name, keep_artifact } => {
            run_remove(warnings, root, config_override, &name, keep_artifact)
        }
    }
}

/// Fails closed in a lean build: the `plugin` surface is not compiled in.
#[cfg(not(feature = "plugins"))]
pub fn run_plugin(
    _warnings: &WarningSink,
    _root: Option<&Path>,
    _config_override: Option<PathBuf>,
    command: PluginCommands,
) -> i32 {
    let operation = match command {
        PluginCommands::List { .. } => "list",
        PluginCommands::Add(_) => "add",
        PluginCommands::Restore(_) => "restore",
        PluginCommands::Update(_) => "update",
        PluginCommands::Info(_) => "info",
        PluginCommands::Search(_) => "search",
        PluginCommands::Schema => "schema",
        PluginCommands::Verify { .. } => "verify",
        PluginCommands::Check { .. } => "check",
        PluginCommands::Remove { .. } => "remove",
    };

    super::dispatch::print_error(
        FailureCode::Plugin,
        crate::plugin::PluginError::PluginsFeatureDisabled {
            operation: operation.to_string(),
        },
    );
    1
}

#[cfg(feature = "plugins")]
fn run_list(warnings: &WarningSink, root: Option<&Path>, config_override: Option<PathBuf>, json: bool) -> i32 {
    let config = match load_config(warnings, root, config_override) {
        Ok(config) => config,
        Err(code) => return code,
    };
    let cache = match PluginCacheRoot::resolve() {
        Ok(cache) => cache,
        Err(error) => {
            print_error(FailureCode::Plugin, error);
            return 1;
        }
    };

    let statuses = manage::list_statuses(&config, &cache);
    if json {
        return print_json(&statuses);
    }

    print_human(&statuses);
    0
}

#[cfg(feature = "plugins")]
fn run_remove(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    name: &str,
    keep_artifact: bool,
) -> i32 {
    let name = match PluginName::new(name) {
        Ok(name) => name,
        Err(error) => {
            print_error(FailureCode::Plugin, error);
            return 1;
        }
    };

    let (_, config_path) = match load_config_with_path(warnings, root, config_override) {
        Ok(pair) => pair,
        Err(code) => return code,
    };
    let cache = match PluginCacheRoot::resolve() {
        Ok(cache) => cache,
        Err(error) => {
            print_error(FailureCode::Plugin, error);
            return 1;
        }
    };

    let plan = match manage::plan_remove(&config_path, &name, keep_artifact, &cache) {
        Ok(plan) => plan,
        Err(error) => {
            print_error(FailureCode::Plugin, error);
            return 1;
        }
    };

    match manage::execute_remove(&plan) {
        Ok(outcome) => {
            print_remove_outcome(&outcome);
            0
        }
        Err(error) => {
            print_error(FailureCode::Plugin, error);
            1
        }
    }
}

#[cfg(feature = "plugins")]
fn print_json(statuses: &[PluginStatus]) -> i32 {
    /// The machine form of `plugin list`: the statuses live under `plugins`, behind the schema
    /// version every JSON surface opens with.
    #[derive(serde::Serialize)]
    struct PluginListJson<'a> {
        plugins: &'a [PluginStatus],
    }

    let list = PluginListJson { plugins: statuses };
    let payload = crate::contract::Versioned::new(&list);
    match serde_json::to_string_pretty(&payload) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(error) => {
            print_error(
                FailureCode::Plugin,
                format!("failed to serialize plugin list to JSON: {error}"),
            );
            1
        }
    }
}

#[cfg(feature = "plugins")]
fn print_human(statuses: &[PluginStatus]) {
    let theme = Theme::stdout();
    if statuses.is_empty() {
        println!("{}", theme.muted("No plugins are configured."));
        return;
    }

    println!("{}", theme.bold(format!("Plugins ({})", statuses.len())));
    for status in statuses {
        print_status(&theme, status);
    }
}

#[cfg(feature = "plugins")]
fn print_status(theme: &Theme, status: &PluginStatus) {
    println!();
    println!(
        "  {} {}",
        theme.accent(&status.name),
        theme.muted(format!("[{}]", status.runtime))
    );
    println!("    source:        {}", optional_value(theme, &status.source));
    println!("    declared_hash: {}", optional_value(theme, &status.declared_hash));
    println!("    installed:     {}", if status.installed { "yes" } else { "no" });
    println!("    digest:        {}", digest_label(theme, status.digest));
}

#[cfg(feature = "plugins")]
fn optional_value(theme: &Theme, value: &Option<String>) -> String {
    match value {
        Some(text) => text.clone(),
        None => theme.muted("(none)"),
    }
}

#[cfg(feature = "plugins")]
fn digest_label(theme: &Theme, state: DigestState) -> String {
    match state {
        DigestState::Matched => theme.success("matched"),
        DigestState::Mismatched => theme.error("mismatched"),
        DigestState::Unknown => theme.muted("unknown"),
    }
}

#[cfg(feature = "plugins")]
fn print_remove_outcome(outcome: &RemoveOutcome) {
    let theme = Theme::stdout();
    println!(
        "{} Removed plugin {} from {}",
        theme.success_icon(),
        theme.accent(&outcome.name),
        outcome.config_path.display()
    );

    print_artifact_outcome(&theme, &outcome.artifact);
}

/// Renders what happened to the artifact, one line per outcome.
#[cfg(feature = "plugins")]
fn print_artifact_outcome(theme: &Theme, outcome: &ArtifactOutcome) {
    match outcome {
        ArtifactOutcome::Deleted(path) => {
            println!("  {} Deleted cached artifact {}", theme.success_icon(), path.display());
        }
        ArtifactOutcome::NotPresent(path) => {
            println!(
                "  {} Cached artifact {} was already absent",
                theme.info_icon(),
                path.display()
            );
        }
        ArtifactOutcome::KeptShared { path, shared_with } => {
            let names = shared_with
                .iter()
                .map(PluginName::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            print_kept(theme, "cached artifact", path, &format!("still referenced by {names}"));
        }
        ArtifactOutcome::KeptRequested(path) => print_kept(theme, "cached artifact", path, "--keep-artifact"),
        ArtifactOutcome::KeptLocal(path) => {
            print_kept(theme, "local source file", path, "remove only deletes cached artifacts");
        }
        ArtifactOutcome::KeptOutsideRoot(path) => {
            print_kept(theme, "artifact", path, "outside the plugin cache root");
        }
        ArtifactOutcome::NotApplicable => {
            println!("  {} No cached artifact to remove", theme.info_icon());
        }
    }
}

/// Renders a kept artifact with its reason. The noun differs per outcome on
/// purpose: a local source file is not a cached artifact.
#[cfg(feature = "plugins")]
fn print_kept(theme: &Theme, noun: &str, path: &Path, reason: &str) {
    println!("  {} Kept {noun} {} ({reason})", theme.info_icon(), path.display());
}
