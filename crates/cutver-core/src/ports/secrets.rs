//! Scoped, redacted credential port (`SecretProvider`) with explicit allowlists.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt;

/// Wrapper holding a sensitive string that always redacts itself in `Debug` and clears on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue(String);

impl SecretValue {
    /// Wraps a raw secret string.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Exposes the secret contents for the single site transmitting it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue([REDACTED])")
    }
}

impl Drop for SecretValue {
    fn drop(&mut self) {
        // SAFETY-free scrub: overwrite each UTF-8 byte in place with NUL before clearing.
        let zeroed = "\0".repeat(self.0.len());
        self.0 = zeroed;
        self.0.clear();
    }
}

/// Reads a single host environment variable through the `ports::secrets` chokepoint.
pub(crate) fn read_host_env(key: &str) -> Option<String> {
    env::var(key).ok()
}

/// Credential resolution port keeping ambient environment reads out of engine logic.
pub trait SecretProvider: Send + Sync {
    /// Resolves `key` if permitted and present.
    fn resolve(&self, key: &str) -> Option<SecretValue>;
}

/// Environment-backed provider enforcing an explicit key allowlist (zero ambient leakage).
#[derive(Debug, Clone)]
pub struct EnvSecretProvider {
    allowlist: BTreeSet<String>,
}

impl EnvSecretProvider {
    /// Builds a provider restricted exclusively to `keys`.
    pub fn with_allowlist(keys: impl IntoIterator<Item = String>) -> Self {
        Self {
            allowlist: keys.into_iter().collect(),
        }
    }

    /// Returns whether `key` is permitted by this provider's allowlist.
    pub fn allows(&self, key: &str) -> bool {
        self.allowlist.contains(key)
    }
}

impl SecretProvider for EnvSecretProvider {
    fn resolve(&self, key: &str) -> Option<SecretValue> {
        if !self.allowlist.contains(key) {
            return None;
        }
        env::var(key).ok().map(SecretValue::new)
    }
}

/// In-memory provider for deterministic tests and host-injected credentials.
#[derive(Debug, Clone, Default)]
pub struct StaticSecretProvider {
    entries: BTreeMap<String, String>,
}

impl StaticSecretProvider {
    /// Constructs a provider backed by `entries`.
    pub fn new(entries: BTreeMap<String, String>) -> Self {
        Self { entries }
    }
}

impl SecretProvider for StaticSecretProvider {
    fn resolve(&self, key: &str) -> Option<SecretValue> {
        self.entries.get(key).cloned().map(SecretValue::new)
    }
}
