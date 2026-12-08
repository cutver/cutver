//! The one place a command line is rewritten before `clap` sees it (ADR-0008, S3).
//!
//! Two jobs live here, and both are rewrites of the same list rather than parser features:
//!
//! - the short aliases this surface documents as its own spelling (`-fr`, and `-nt` inside `init`);
//! - the 2.0.0 shim: the six verbs that moved under a noun stay reachable under their 1.x name, and a
//!   deprecated spelling says so on **stderr** before the command runs, so a `--json` payload on stdout
//!   stays one parseable object.
//!
//! It runs at the process boundary (`src/main.rs`) because it has to: once `bump` is not a subcommand,
//! argv normalization is the only thing that can still spell it.

use crate::cli::style;

/// The release that removes every spelling the shim accepts.
///
/// It is written down once, in the sentence, because a warning that does not say when a spelling dies
/// is a warning nobody schedules (S3).
pub const REMOVAL_VERSION: &str = "3.0.0";

/// One verb that moved under a noun in 2.0.0, and the words that replace it (S2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved {
    /// The first-level verb 1.x spelled, without `cutver`.
    pub verb: &'static str,
    /// The noun and verb that replace it, without `cutver`.
    pub replacement: &'static str,
}

impl Moved {
    /// The message a deprecated spelling prints, in the voice the configuration deprecations use
    /// (`crates/cutver-core/src/config/deprecations.rs`): what is deprecated, what to write instead,
    /// and the release that removes it. The renderer adds the `warning: ` prefix.
    pub fn warning(&self) -> String {
        format!(
            "cutver {} is deprecated, use cutver {}; it will be removed in {REMOVAL_VERSION}",
            self.verb, self.replacement
        )
    }
}

/// Every verb that moved, in the order S2 lists it. One row is the whole registry: a second place that
/// knows a spelling moved is a place that can disagree with this one.
pub const MOVED: [Moved; 6] = [
    Moved {
        verb: "bump",
        replacement: "release bump",
    },
    Moved {
        verb: "plan",
        replacement: "release plan",
    },
    Moved {
        verb: "publish",
        replacement: "release publish",
    },
    Moved {
        verb: "init",
        replacement: "config init",
    },
    Moved {
        verb: "open",
        replacement: "repo open",
    },
    Moved {
        verb: "attest",
        replacement: "gate attest",
    },
];

/// The global flags that take a value, so the token after them is that value and not the command.
///
/// `GlobalArgs` (`args/global.rs`) declares exactly two that do: `--config` and `--root`; its other
/// three (`--ci`, `--no-ci`, `--verbose`) take none. `-c` is the same switch as `--config` and is listed
/// separately because the shim sees tokens, not clap identifiers — which makes this three rows for two
/// flags on purpose, not a miscount. `cutver --config bump doctor` names its configuration file `bump`,
/// and a shim that renamed it would answer a different question than the one asked.
const VALUES_BEFORE_COMMAND: [&str; 3] = ["-c", "--config", "--root"];

/// Normalizes command-line arguments before handing them off to `clap` (S3).
pub fn normalize_args<I, T>(args: I) -> Vec<String>
where
    I: IntoIterator<Item = T>,
    T: Into<String>,
{
    let (normalized, moved) = rewrite(args);
    if let Some(moved) = moved {
        style::warn_degradation(moved.warning());
    }
    normalized
}

/// The rewrite itself, plus the one deprecation it found.
///
/// It returns the deprecation instead of printing it so the sentence is assertable without capturing
/// stderr: [`normalize_args`] is the only caller, and it has exactly one place to print.
pub fn rewrite<I, T>(args: I) -> (Vec<String>, Option<Moved>)
where
    I: IntoIterator<Item = T>,
    T: Into<String>,
{
    let tokens: Vec<String> = args.into_iter().map(Into::into).collect();
    let found = command_index(&tokens).and_then(|index| {
        MOVED
            .iter()
            .copied()
            .find(|moved| moved.verb == tokens[index])
            .map(|moved| (index, moved))
    });

    let mut renamed: Vec<String> = Vec::with_capacity(tokens.len() + 1);
    for (index, token) in tokens.into_iter().enumerate() {
        match found {
            Some((verb_at, moved)) if index == verb_at => {
                renamed.extend(moved.replacement.split(' ').map(str::to_string));
            }
            _ => renamed.push(token),
        }
    }

    let mut normalized = Vec::with_capacity(renamed.len());
    let mut in_init = false;
    for token in renamed {
        if token == "-fr" {
            normalized.push("--first-release".to_string());
        } else if in_init && token == "-nt" {
            normalized.push("--no-template".to_string());
        } else {
            in_init = token == "init";
            normalized.push(token);
        }
    }
    (normalized, found.map(|(_, moved)| moved))
}

/// Where the command starts: the first token after the program name that is neither a flag nor a flag's
/// value, and `None` once a `--` separator is reached, because nothing after it is a command either.
fn command_index(tokens: &[String]) -> Option<usize> {
    // `tokens[0]` is the program name, which is never a verb this shim may rename.
    let mut index = 1;
    while index < tokens.len() {
        let token = tokens[index].as_str();
        if token == "--" {
            return None;
        }
        index += 1;
        if VALUES_BEFORE_COMMAND.contains(&token) {
            index += 1;
        } else if !token.starts_with('-') {
            return Some(index - 1);
        }
    }
    None
}
