//! `[needs.<phase>]`: what a release phase needs before its first irreversible step (#326 gap 8).
//!
//! The table declares, per phase, the environment variables and the files that phase needs. A phase
//! set is closed by design — `bump`, `push`, `publish` are the three phases the tool has a real
//! boundary for — and so is the key set of each table, because a declaration nothing reads is worse
//! than no declaration at all.
//!
//! **Two checks, both local.** `env` is met when the variable is present and non-blank: a CI secret
//! nobody populated arrives as an empty string, and treating that as present would send the release
//! to a registry with nothing to authenticate with. `path` is met when the file exists and is
//! readable; a leading `~` expands to the home directory and a relative path resolves against
//! [`Config::root_dir`](crate::config::Config), the rule every declared path already follows. A
//! `network` probe is deliberately **not** a key: it would need an HTTP client and would declare a
//! promise nothing verifies, which is the lie this repository refuses (`docs/reference/
//! configuration-tables.md` states the absence and its reason).
//!
//! **Resolution is injectable.** [`Needs::resolve`] binds the resolver to the process environment at
//! I/O boundaries only, and [`Needs::resolved`] takes the lookup, so a test never touches ambient
//! state (Pillar IV.1) — the same split `plugin/cache.rs` and `cli/ci.rs` already use.

use std::fs::File;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use toml_edit::{Item, Value};

use super::types::ConfigError;

/// The phases a need may be declared for, in the order every surface reports them.
pub const PHASES: [&str; 3] = ["bump", "push", "publish"];

/// The `[needs]` table: the three phases above and nothing else.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Needs {
    #[serde(default)]
    pub bump: PhaseNeeds,
    #[serde(default)]
    pub push: PhaseNeeds,
    #[serde(default)]
    pub publish: PhaseNeeds,
}

/// One `[needs.<phase>]` table, with both keys defaulting to empty.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct PhaseNeeds {
    /// Variables the phase needs, in declaration order.
    #[serde(default)]
    pub env: Vec<String>,
    /// Files the phase needs, in declaration order, exactly as the document spells them.
    #[serde(default)]
    pub path: Vec<String>,
}

/// What a need asks for. Both are decidable locally, which is why they are the only two kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedKind {
    Env,
    Path,
}

impl NeedKind {
    /// The spelling the machine and human surfaces both use.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::Path => "path",
        }
    }
}

/// Whether the host this command runs on can meet the need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedStatus {
    /// The variable is present and non-empty, or the file exists and is readable.
    Applied,
    /// The variable is absent or blank, or the file cannot be read.
    Unmet,
}

impl NeedStatus {
    /// The spelling the machine and human surfaces both use.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unmet => "unmet",
        }
    }
}

/// One declared need, as `doctor --json` and `plan --json` report it.
///
/// `name` is the spelling the document wrote, never the resolved path: a diagnosis reports what was
/// declared, and a reader has to be able to find it in `cutver.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Need {
    pub phase: &'static str,
    pub kind: NeedKind,
    pub name: String,
    pub status: NeedStatus,
}

impl Needs {
    /// True when no phase declares a need, which is what keeps an undeclared project's `plan --json`
    /// byte-identical to the object it printed before this table existed (S5).
    pub fn is_empty(&self) -> bool {
        self.phases().iter().all(|(_, declared)| declared.is_empty())
    }

    /// Every declared need with the status this host gives it, ordered by [`PHASES`], `env` before
    /// `path`, then declaration order.
    pub fn resolve(&self, root_dir: &Path) -> Vec<Need> {
        self.resolved(root_dir, crate::ports::secrets::read_host_env)
    }

    /// The pure resolver: every declared need, asked of an injected lookup instead of the process
    /// environment.
    pub fn resolved(&self, root_dir: &Path, lookup: impl Fn(&str) -> Option<String>) -> Vec<Need> {
        let home = home(&lookup);
        let mut needs = Vec::new();
        for (phase, declared) in self.phases() {
            for name in &declared.env {
                needs.push(Need {
                    phase,
                    kind: NeedKind::Env,
                    name: name.clone(),
                    status: env_status(lookup(name)),
                });
            }
            for name in &declared.path {
                needs.push(Need {
                    phase,
                    kind: NeedKind::Path,
                    name: name.clone(),
                    status: path_status(name, root_dir, home.as_deref()),
                });
            }
        }
        needs
    }

    /// The three phases in reporting order, with the name every surface spells.
    fn phases(&self) -> [(&'static str, &PhaseNeeds); 3] {
        [("bump", &self.bump), ("push", &self.push), ("publish", &self.publish)]
    }
}

impl PhaseNeeds {
    fn is_empty(&self) -> bool {
        self.env.is_empty() && self.path.is_empty()
    }
}

/// The schema pass over `[needs]`: a closed phase set, and a closed key set inside each phase.
///
/// Both table forms are checked, because `toml_edit` records `[needs.push]` and
/// `[needs] push = { env = [...] }` as different items — and the phase's **name** is read before its
/// shape, because an inline `needs = { deploy = "x" }` is a value rather than a table and serde
/// ignores the unknown field: a pass that looked only at tables would report the document valid with
/// the declaration silently gone (S1).
pub(crate) fn check(item: &Item) -> Result<(), ConfigError> {
    match item {
        Item::Table(phases) => {
            for (phase, value) in phases.iter() {
                check_phase(phase, keys_of_item(value))?;
            }
        }
        Item::Value(Value::InlineTable(phases)) => {
            for (phase, value) in phases.iter() {
                check_phase(phase, keys_of_value(value))?;
            }
        }
        // A scalar `[needs]` cannot declare anything; serde reports the shape it expected.
        _ => {}
    }
    Ok(())
}

/// The keys of a phase recorded as `[needs.<phase>]`, or `None` when its value is not a table at all.
fn keys_of_item(item: &Item) -> Option<Vec<&str>> {
    match item {
        Item::Table(table) => Some(table.iter().map(|(key, _)| key).collect()),
        Item::Value(value) => keys_of_value(value),
        _ => None,
    }
}

/// The keys of a phase recorded as an inline table, in either spelling.
fn keys_of_value(value: &Value) -> Option<Vec<&str>> {
    match value {
        Value::InlineTable(table) => Some(table.iter().map(|(key, _)| key).collect()),
        _ => None,
    }
}

/// Accepts only the three declared phases and, inside one, only `env` and `path`.
fn check_phase(phase: &str, keys: Option<Vec<&str>>) -> Result<(), ConfigError> {
    if !PHASES.contains(&phase) {
        return Err(ConfigError::NeedsUnknownPhase {
            phase: phase.to_string(),
        });
    }
    // A declared phase whose value is not a table (`[needs] push = "x"`) never reaches this pass:
    // serde has already refused the shape, naming the line it is on. Reaching `None` here therefore
    // means there is no key to check, never that a table was accepted unread.
    let Some(keys) = keys else {
        return Ok(());
    };
    match keys
        .into_iter()
        .find(|key| !super::validation::keys::NEEDS_KEYS.contains(key))
    {
        Some(key) => Err(ConfigError::UnknownKey {
            table: format!("needs.{phase}"),
            key: key.to_string(),
        }),
        None => Ok(()),
    }
}

/// A need is met by a variable that is present **and non-blank**: a value that is only whitespace is
/// not a credential (S2).
fn env_status(value: Option<String>) -> NeedStatus {
    match value {
        Some(value) if !value.trim().is_empty() => NeedStatus::Applied,
        _ => NeedStatus::Unmet,
    }
}

/// A need is met by a file that exists and can be opened (S3).
///
/// A `~` that cannot be expanded — no `HOME`, no `USERPROFILE` — leaves the need unmet rather than
/// guessing a directory, and a file that exists but cannot be read is unmet too: the phase would
/// fail on it, so reporting it as applied would be the lie this table exists to avoid.
fn path_status(declared: &str, root_dir: &Path, home: Option<&Path>) -> NeedStatus {
    let Some(path) = absolute(declared, root_dir, home) else {
        return NeedStatus::Unmet;
    };
    if File::open(path).is_ok() {
        NeedStatus::Applied
    } else {
        NeedStatus::Unmet
    }
}

/// The path a declared spelling names: `~` against the home directory, anything relative against
/// [`Config::root_dir`](crate::config::Config).
fn absolute(declared: &str, root_dir: &Path, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(relative) = home_relative(declared) {
        return Some(if relative.is_empty() {
            home?.to_path_buf()
        } else {
            home?.join(relative)
        });
    }
    let path = Path::new(declared);
    Some(if path.is_absolute() {
        path.to_path_buf()
    } else {
        root_dir.join(path)
    })
}

/// The part after a leading `~`, when the spelling really is home-relative.
///
/// `~someone` is not this tool's syntax and stays a literal relative path instead of silently
/// becoming a path under the user's own home.
fn home_relative(declared: &str) -> Option<&str> {
    match declared.strip_prefix('~') {
        Some("") => Some(""),
        Some(rest) if rest.starts_with('/') || rest.starts_with('\\') => Some(rest.trim_start_matches(['/', '\\'])),
        _ => None,
    }
}

/// The home directory a leading `~` expands to, from the injected lookup, with the same precedence
/// `plugin/cache.rs` uses.
fn home(lookup: &impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let non_blank = |key: &str| lookup(key).filter(|value| !value.trim().is_empty());
    non_blank("HOME")
        .or_else(|| non_blank("USERPROFILE"))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests;
