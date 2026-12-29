//! The `[hooks]` table: shell commands and policies across the two-phase release lifecycle (ADR-0019).
//!
//! Lives beside `types.rs` so that file stays under its recorded source-line cap
//! (`tests/source_line_budget.rs`). Every hook slot accepts a single string, a list of strings, or a
//! structured table (`{ command? / commands?, when?, channels?, timeout_seconds?, env?, stage_paths? }`),
//! keeping existing `cutver.toml` files backward compatible.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};
use toml_edit::{Item, Value};

use super::types::ConfigError;

/// Sub-keys accepted inside a `[hooks.<slot>]` table.
pub const HOOK_SPEC_KEYS: &[&str] = &[
    "command",
    "commands",
    "when",
    "channels",
    "timeout_seconds",
    "env",
    "stage_paths",
];

/// Channel track filter for a shell hook.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HookWhen {
    #[default]
    Always,
    StableOnly,
    PrereleaseOnly,
}

/// One configured lifecycle hook slot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HookSpec {
    pub commands: Vec<String>,
    pub when: HookWhen,
    pub channels: Vec<String>,
    pub timeout_seconds: Option<u64>,
    pub env: BTreeMap<String, String>,
    pub stage_paths: Vec<String>,
}

impl HookSpec {
    /// All commands executed sequentially when this hook fires.
    pub fn commands(&self) -> &[String] {
        &self.commands
    }

    /// First command in this hook, if any.
    pub fn first_command(&self) -> Option<&str> {
        self.commands.first().map(String::as_str)
    }

    /// Whether this hook applies to `channel` (`"stable"` or a prerelease identifier).
    pub fn matches_channel(&self, channel: &str) -> bool {
        let is_stable = channel.eq_ignore_ascii_case("stable");
        let when_ok = match self.when {
            HookWhen::Always => true,
            HookWhen::StableOnly => is_stable,
            HookWhen::PrereleaseOnly => !is_stable,
        };
        if !when_ok {
            return false;
        }
        self.channels.is_empty() || self.channels.iter().any(|c| c.eq_ignore_ascii_case(channel))
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawHookSpec {
    Single(String),
    List(Vec<String>),
    Table(RawHookTable),
}

#[derive(Deserialize)]
struct RawHookTable {
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    commands: Vec<String>,
    #[serde(default)]
    when: HookWhen,
    #[serde(default)]
    channels: Vec<String>,
    #[serde(default)]
    timeout_seconds: Option<u64>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    stage_paths: Vec<String>,
}

impl<'de> Deserialize<'de> for HookSpec {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        match RawHookSpec::deserialize(deserializer)? {
            RawHookSpec::Single(cmd) => Ok(Self {
                commands: vec![cmd],
                ..Self::default()
            }),
            RawHookSpec::List(commands) => Ok(Self {
                commands,
                ..Self::default()
            }),
            RawHookSpec::Table(t) => {
                if t.command.is_some() && !t.commands.is_empty() {
                    return Err(serde::de::Error::custom(
                        "hook table must declare either 'command' or 'commands', not both",
                    ));
                }
                let commands = match t.command {
                    Some(cmd) => vec![cmd],
                    None => t.commands,
                };
                Ok(Self {
                    commands,
                    when: t.when,
                    channels: t.channels,
                    timeout_seconds: t.timeout_seconds,
                    env: t.env,
                    stage_paths: t.stage_paths,
                })
            }
        }
    }
}

/// The `[hooks]` table across the release lifecycle.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Hooks {
    pub pre_bump: Option<HookSpec>,
    pub post_bump: Option<HookSpec>,
    pub post_commit: Option<HookSpec>,
    pub pre_publish: Option<HookSpec>,
    pub post_tag: Option<HookSpec>,
    pub post_push: Option<HookSpec>,
    pub post_release: Option<HookSpec>,
    pub pre_promote: Option<HookSpec>,
    pub post_promote: Option<HookSpec>,
    pub post_notes_sync: Option<HookSpec>,
    pub on_rollback: Option<HookSpec>,
    pub on_publish_failed: Option<HookSpec>,
    /// Default timeout in seconds applied to any hook without its own `timeout_seconds`.
    #[serde(default)]
    pub default_timeout: Option<u64>,
    /// Explicit repository-relative paths allowed into the release commit alongside `KNOWN_LOCKFILES`.
    #[serde(default)]
    pub stage_paths: Vec<String>,
}

impl Hooks {
    fn slots(&self) -> [(&'static str, Option<&HookSpec>); 12] {
        [
            ("pre_bump", self.pre_bump.as_ref()),
            ("post_bump", self.post_bump.as_ref()),
            ("post_commit", self.post_commit.as_ref()),
            ("pre_publish", self.pre_publish.as_ref()),
            ("post_tag", self.post_tag.as_ref()),
            ("post_push", self.post_push.as_ref()),
            ("post_release", self.post_release.as_ref()),
            ("pre_promote", self.pre_promote.as_ref()),
            ("post_promote", self.post_promote.as_ref()),
            ("post_notes_sync", self.post_notes_sync.as_ref()),
            ("on_rollback", self.on_rollback.as_ref()),
            ("on_publish_failed", self.on_publish_failed.as_ref()),
        ]
    }

    /// Validates timeouts, command non-emptiness, and `stage_paths` confinement.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.default_timeout == Some(0) {
            return Err(ConfigError::HooksInvalidTimeout("default_timeout".into()));
        }
        for path in &self.stage_paths {
            validate_stage_path("hooks.stage_paths", path)?;
        }
        for (name, spec) in self.slots() {
            let Some(spec) = spec else { continue };
            if spec.timeout_seconds == Some(0) {
                return Err(ConfigError::HooksInvalidTimeout(name.into()));
            }
            if spec.commands.is_empty() || spec.commands.iter().any(|c| c.trim().is_empty()) {
                return Err(ConfigError::HooksInvalidTimeout(format!(
                    "{name} (command must not be blank)"
                )));
            }
            if !spec.stage_paths.is_empty() && name != "post_bump" {
                return Err(ConfigError::UnknownKey {
                    table: format!("hooks.{name}"),
                    key: "stage_paths".to_string(),
                });
            }
            for path in &spec.stage_paths {
                validate_stage_path(&format!("hooks.{name}.stage_paths"), path)?;
            }
        }
        Ok(())
    }

    /// Returns merged `post_bump` stage paths from `[hooks] stage_paths` and `[hooks.post_bump] stage_paths`.
    pub fn post_bump_stage_paths(&self) -> Vec<String> {
        let mut out = self.stage_paths.clone();
        if let Some(post_bump) = &self.post_bump {
            for p in &post_bump.stage_paths {
                if !out.contains(p) {
                    out.push(p.clone());
                }
            }
        }
        out
    }
}

fn validate_stage_path(table: &str, raw: &str) -> Result<(), ConfigError> {
    let trimmed = raw.trim();
    let invalid = trimmed.is_empty()
        || trimmed == "."
        || trimmed == "./"
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains(':')
        || trimmed.split(['/', '\\']).any(|part| part == "..");
    if invalid {
        return Err(ConfigError::TemplatePathInvalid {
            path: table.to_string(),
            template: raw.to_string(),
        });
    }
    Ok(())
}

/// Validates `[hooks]` keys and any `[hooks.<slot>]` sub-table keys before serde deserialization.
pub(crate) fn check(item: &Item) -> Result<(), ConfigError> {
    let allowed = super::validation::keys::HOOKS_KEYS;
    match item {
        Item::Table(table) => {
            for (key, value) in table.iter() {
                if !allowed.contains(&key) {
                    return Err(ConfigError::UnknownKey {
                        table: "hooks".to_string(),
                        key: key.to_string(),
                    });
                }
                check_slot_item(key, value)?;
            }
        }
        Item::Value(Value::InlineTable(table)) => {
            for (key, value) in table.iter() {
                if !allowed.contains(&key) {
                    return Err(ConfigError::UnknownKey {
                        table: "hooks".to_string(),
                        key: key.to_string(),
                    });
                }
                check_slot_value(key, value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn check_slot_item(slot: &str, item: &Item) -> Result<(), ConfigError> {
    if matches!(slot, "default_timeout" | "stage_paths") {
        return Ok(());
    }
    match item {
        Item::Table(table) => {
            for (key, _) in table.iter() {
                if !HOOK_SPEC_KEYS.contains(&key) && key != "env" {
                    return Err(ConfigError::UnknownKey {
                        table: format!("hooks.{slot}"),
                        key: key.to_string(),
                    });
                }
            }
        }
        Item::Value(value) => check_slot_value(slot, value)?,
        _ => {}
    }
    Ok(())
}

fn check_slot_value(slot: &str, value: &Value) -> Result<(), ConfigError> {
    if matches!(slot, "default_timeout" | "stage_paths") {
        return Ok(());
    }
    if let Value::InlineTable(table) = value {
        for (key, _) in table.iter() {
            if !HOOK_SPEC_KEYS.contains(&key) {
                return Err(ConfigError::UnknownKey {
                    table: format!("hooks.{slot}"),
                    key: key.to_string(),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
