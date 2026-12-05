//! How the CLI loads a configuration, and where the warnings that load produces are rendered (#272,
//! #438 S7).
//!
//! The engine's half is `crates/cutver-core/src/warnings.rs`: it produces the sentence and owns the "report each one once"
//! rule, and it renders nothing. This module is the other half — one [`WarningSink`] per invocation,
//! built here because the channels belong to the CLI layer, and one place where every load reports
//! what the document it read still carries. The dependency arrow is `cli → warnings`, never back.

use std::path::{Path, PathBuf};

use super::dispatch::{print_error, print_error_prefixed};
use crate::cli::ci;
use crate::cli::machine::FailureCode;
use crate::cli::root::repository_start;
use crate::cli::style;
use crate::config;
use crate::warnings::WarningSink;

/// The sink one invocation reports into, on both channels a reader may be listening on.
///
/// It is built once, at the top of [`super::dispatch::run`], so the "report each sentence once" rule
/// spans the whole command: a command that loads its configuration twice warns once, and a second
/// invocation in the same process gets its own warning instead of inheriting the first one's silence.
pub(super) fn warning_sink() -> WarningSink {
    WarningSink::new(|message: &str| {
        style::warn_degradation(message);
        ci::annotate_warning(message);
    })
}

/// Hands the deprecations a loaded document still carries to this invocation's sink.
///
/// `Config::deprecations` is what the engine's scan found; the sentence reaches a reader only through
/// the sink the CLI built, so loading a document and reporting it stay separate steps.
pub(super) fn report_deprecations(warnings: &WarningSink, config: &config::Config) {
    warnings.deprecations(&config.deprecations);
}

pub fn load_config(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_path: Option<PathBuf>,
) -> Result<config::Config, i32> {
    load_config_with_path(warnings, root, config_path).map(|(config, _)| config)
}

/// Loads the config and returns it alongside the resolved config file path.
///
/// The path is what `plugin remove` edits with `toml_edit`: an explicit
/// `--config` is used verbatim (resolved against the current directory), and a
/// discovered config is always the `cutver.toml` inside the resolved root.
/// Discovery itself stays in [`config::discover`] (Pillar V.6).
///
/// `root` is `--root <PATH>` when this invocation named one (#346 block 3): both the discovery start
/// directory and the base a relative `--config` resolves against. With no flag it is `None`, and both
/// answer the process working directory exactly as they did before the flag existed.
pub fn load_config_with_path(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_path: Option<PathBuf>,
) -> Result<(config::Config, PathBuf), i32> {
    match config_path {
        Some(path) => {
            let resolved = resolve_input(root, path);
            config::load(&resolved)
                .map(|config| {
                    report_deprecations(warnings, &config);
                    (config, resolved)
                })
                .map_err(report_config_error)
        }
        None => {
            let start_dir = match repository_start(root) {
                Ok(dir) => dir,
                Err(e) => {
                    print_error(
                        FailureCode::Config,
                        format!("unable to determine current directory: {e}"),
                    );
                    return Err(1);
                }
            };
            config::discover(&start_dir)
                .map(|config| {
                    report_deprecations(warnings, &config);
                    let path = config.root_dir.join("cutver.toml");
                    (config, path)
                })
                .map_err(report_config_error)
        }
    }
}

/// Resolves a path an invocation named — `--config`, `--path` — against the invocation's root.
///
/// An absolute path is answered verbatim. A relative one is joined onto the repository this
/// invocation answers about: the process working directory when no `--root` was given, which is the
/// absolute spelling a relative `--config` always produced (`absolute_config_path` before the flag
/// existed), and the named root when one was, so a flag and a root that disagree cannot silently read
/// two repositories. A working directory or root that cannot be read leaves the path relative, as it
/// always did.
///
/// One helper for every reader on purpose: `load_config`, the changelog's own configuration override
/// and `open` all answer here, so a relative `--config` cannot be resolved against `--root` by one
/// command and read raw from the process directory by the next (#346 block 3, S7).
pub(crate) fn resolve_input(root: Option<&Path>, path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        return path;
    }

    // `repository_start(None)` is `std::env::current_dir()`, so the no-flag branch is the baseline
    // join and not a second rule that could drift from it.
    repository_start(root).map(|start| start.join(&path)).unwrap_or(path)
}

fn report_config_error(error: config::ConfigError) -> i32 {
    print_error_prefixed(FailureCode::Config, "Error loading config:", error);
    1
}

pub fn resolve_changelog_path(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    path: Option<PathBuf>,
) -> Result<PathBuf, i32> {
    if let Some(p) = path {
        // `--path` is answered as given unless the invocation named a root: the path this read prints in
        // a failure is the one the user typed, byte for byte, and `--root` is the only thing that makes
        // it absolute. `resolve_input` is the `--config` rule, which was always absolute.
        return Ok(match root {
            Some(_) => resolve_input(root, p),
            None => p,
        });
    }

    let config_result = match config_override {
        Some(p) => config::load(resolve_input(root, p.to_path_buf())),
        None => match repository_start(root) {
            Ok(dir) => config::discover(dir),
            Err(e) => {
                print_error(
                    FailureCode::Changelog,
                    format!("unable to determine current directory: {e}"),
                );
                return Err(1);
            }
        },
    };

    match config_result {
        Ok(config) => {
            report_deprecations(warnings, &config);
            if let Some(ref cl_path) = config.changelog.path {
                let cl_pb = Path::new(cl_path);
                if cl_pb.is_absolute() {
                    Ok(cl_pb.to_path_buf())
                } else {
                    Ok(config.root_dir.join(cl_pb))
                }
            } else {
                let candidate = config.root_dir.join("CHANGELOG.md");
                if candidate.exists() {
                    Ok(candidate)
                } else {
                    let fallback = PathBuf::from("CHANGELOG.md");
                    if fallback.exists() {
                        Ok(fallback)
                    } else {
                        print_error(
                            FailureCode::Changelog,
                            "no changelog path configured and CHANGELOG.md not found",
                        );
                        Err(1)
                    }
                }
            }
        }
        Err(e) => {
            let fallback = PathBuf::from("CHANGELOG.md");
            if fallback.exists() {
                Ok(fallback)
            } else {
                print_error(FailureCode::Changelog, e);
                Err(1)
            }
        }
    }
}
