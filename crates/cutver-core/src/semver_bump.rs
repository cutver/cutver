use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use semver::Version;
use thiserror::Error;

/// The wire form is lowercase (`"patch"`, `"minor"`, `"major"`), which is the spelling every
/// JSON surface already uses for a level. Two spellings of one concept is the drift #267 exists to
/// prevent, and this form becomes a promise the moment `cutver-core` is published (#438 S12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bump {
    Patch,
    Minor,
    Major,
}

pub fn bump(version: &Version, bump: Bump) -> Version {
    let mut next = Version::new(version.major, version.minor, version.patch);
    match bump {
        Bump::Patch => next.patch += 1,
        Bump::Minor => {
            next.minor += 1;
            next.patch = 0;
        }
        Bump::Major => {
            next.major += 1;
            next.minor = 0;
            next.patch = 0;
        }
    }
    next
}

/// Errors returned when parsing a prerelease channel name or [`Channel`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChannelError {
    #[error("channel name must not be empty")]
    Empty,
    #[error(
        "invalid channel '{value}': must contain only ASCII lowercase letters, digits, and hyphens, \
         start and end with an alphanumeric character, and contain at least one letter \
         (examples: alpha, beta, rc, dev, canary, preview, stable)"
    )]
    Invalid { value: String },
}

/// A validated lowercase SemVer 2.0 prerelease channel identifier (for example `alpha`, `beta`,
/// `rc`, `dev`, `canary`, or `preview`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChannelName(String);

impl ChannelName {
    /// Parses a prerelease channel identifier.
    ///
    /// Rejects empty strings, `"stable"` (reserved for [`Channel::Stable`]), uppercase letters,
    /// dots, leading/trailing hyphens, non-ASCII characters, and purely numeric identifiers.
    pub fn parse(raw: &str) -> Result<Self, ChannelError> {
        if raw.is_empty() {
            return Err(ChannelError::Empty);
        }
        if raw == "stable" {
            return Err(ChannelError::Invalid { value: raw.to_string() });
        }
        let bytes = raw.as_bytes();
        let valid_edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        let valid_body = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        let has_letter = bytes.iter().any(|b| b.is_ascii_lowercase());
        let first_ok = bytes.first().is_some_and(|&b| valid_edge(b));
        let last_ok = bytes.last().is_some_and(|&b| valid_edge(b));
        let body_ok = bytes.iter().all(|&b| valid_body(b));
        if !first_ok || !last_ok || !body_ok || !has_letter {
            return Err(ChannelError::Invalid { value: raw.to_string() });
        }
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChannelName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for ChannelName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl FromStr for ChannelName {
    type Err = ChannelError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// The prerelease channel a release is published on (`--channel`, ADR-0005, ADR-0012).
///
/// `Stable` is the release itself with no prerelease segment. `Prerelease` carries any validated
/// lowercase SemVer identifier (common rungs are `alpha`, `beta`, `rc`, plus custom identifiers
/// such as `dev`, `canary`, `preview`, or `nightly`). The bare word "channel" always means this
/// ladder; the CI output channel and the gate channel always carry their qualifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Channel {
    Stable,
    Prerelease(ChannelName),
}

impl Channel {
    pub fn parse(raw: &str) -> Result<Self, ChannelError> {
        if raw.is_empty() {
            return Err(ChannelError::Empty);
        }
        if raw == "stable" {
            return Ok(Self::Stable);
        }
        ChannelName::parse(raw).map(Self::Prerelease)
    }

    pub fn stable() -> Self {
        Self::Stable
    }

    pub fn alpha() -> Self {
        Self::Prerelease(ChannelName("alpha".to_string()))
    }

    pub fn beta() -> Self {
        Self::Prerelease(ChannelName("beta".to_string()))
    }

    pub fn rc() -> Self {
        Self::Prerelease(ChannelName("rc".to_string()))
    }

    /// The identifier the version carries, or `"stable"` for a release.
    pub fn as_str(&self) -> &str {
        match self {
            Channel::Stable => "stable",
            Channel::Prerelease(name) => name.as_str(),
        }
    }

    pub fn is_stable(&self) -> bool {
        matches!(self, Channel::Stable)
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for Channel {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl FromStr for Channel {
    type Err = ChannelError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Refusals returned when a prerelease promotion cannot move forward safely in SemVer 2.0 order.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PromotionError {
    #[error(
        "version '{current}' is already stable and has no prerelease to promote\n  \
         Where: prerelease promotion, before any file, commit or tag is written\n  \
         Fix: use `cutver release bump <patch|minor|major|auto>` to cut a new stable release, \
         or `cutver release bump <level> --channel <channel>` to start a prerelease. Nothing was written."
    )]
    AlreadyStable { current: Version },
    #[error(
        "cannot promote '{current}' to channel '{target}': candidate '{candidate}' is not greater than \
         '{current}' in SemVer 2.0 precedence order\n  \
         Where: prerelease promotion, before any file, commit or tag is written\n  \
         Fix: SemVer 2.0 compares prerelease identifiers lexicographically (for example `alpha < beta < canary < dev < preview < rc`). \
         Choose a channel that sorts after '{current}', promote to `stable`, or cut a higher base version with \
         `cutver release bump <level> --channel {target}`. Nothing was written."
    )]
    Downgrade {
        current: Version,
        target: Channel,
        candidate: Version,
    },
}

/// The version `channel` makes of the version the level cut.
///
/// A prerelease channel starts its own counter at `1` on the base version, so `1.3.0` on `alpha` is
/// `1.3.0-alpha.1`. `stable` adds nothing: the base already carries no prerelease segment. What a
/// channel does to a version that is *already* a prerelease is promotion — [`next_on_channel`] is
/// the one place that decides between the two.
pub fn apply_channel(version: &Version, channel: &Channel) -> Version {
    let mut next = version.clone();
    if let Channel::Prerelease(name) = channel {
        next.pre = counter(name, 1);
    }
    next
}

/// Promotes an existing prerelease version forward along `target` in SemVer 2.0 precedence order.
///
/// Fails closed with [`PromotionError::AlreadyStable`] when `current` has no prerelease segment,
/// and with [`PromotionError::Downgrade`] when the resulting candidate is not strictly greater
/// than `current` under `Version::cmp_precedence`.
pub fn promote(current: &Version, target: &Channel) -> Result<Version, PromotionError> {
    if current.pre.is_empty() {
        return Err(PromotionError::AlreadyStable {
            current: current.clone(),
        });
    }
    let mut candidate = Version::new(current.major, current.minor, current.patch);
    if let Channel::Prerelease(name) = target {
        candidate.pre = if name.as_str() == channel_of(current) {
            increment_counter(&current.pre)
        } else {
            counter(name, 1)
        };
    }
    if candidate.cmp_precedence(current) != Ordering::Greater {
        return Err(PromotionError::Downgrade {
            current: current.clone(),
            target: target.clone(),
            candidate,
        });
    }
    Ok(candidate)
}

/// The version a channel makes of the workspace it is asked to release.
///
/// `level_version` decides the answer only when the workspace is on a stable version: a named
/// level survives `--channel stable` (`1.2.3` minor becomes `1.3.0`), and a prerelease channel
/// starts its counter on that base (`1.3.0-alpha.1`). When the workspace is already on a
/// prerelease, the level is ignored and [`promote`] advances it forward-only.
pub fn next_on_channel(
    current: &Version,
    level_version: &Version,
    channel: &Channel,
) -> Result<Version, PromotionError> {
    if current.pre.is_empty() {
        return Ok(apply_channel(level_version, channel));
    }
    promote(current, channel)
}

fn counter(name: &ChannelName, value: u64) -> semver::Prerelease {
    semver::Prerelease::new(&format!("{}.{value}", name.as_str()))
        .expect("a validated channel name and a counter are a valid prerelease")
}

/// The next counter on the suffix the version already carries: `alpha.1` → `alpha.2`.
///
/// A suffix with no numeric counter (`alpha`) starts at `1`, and a counter that cannot go higher
/// saturates instead of wrapping, so [`promote`] refuses it as a non-advancing candidate.
fn increment_counter(pre: &semver::Prerelease) -> semver::Prerelease {
    let mut parts = pre.as_str().split('.');
    let name = parts.next().unwrap_or_default();
    let value = parts.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    semver::Prerelease::new(&format!("{name}.{}", value.saturating_add(1)))
        .expect("a validated channel name and a counter are a valid prerelease")
}

/// The channel a version is already published on, as the version itself reads: `stable` for a
/// release, the identifier it carries for a prerelease.
pub fn channel_of(version: &Version) -> &str {
    if version.pre.is_empty() {
        Channel::Stable.as_str()
    } else {
        version
            .pre
            .as_str()
            .split('.')
            .next()
            .unwrap_or(Channel::Stable.as_str())
    }
}

#[cfg(test)]
mod tests;
