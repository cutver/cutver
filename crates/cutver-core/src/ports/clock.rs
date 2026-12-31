//! Deterministic clock port (`Clock`) for changelogs, event envelopes, and audit records.

#![forbid(unsafe_code)]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Source of UTC wall-clock instants injected into the engine boundary.
pub trait Clock: Send + Sync {
    /// Returns the current instant.
    fn now_utc(&self) -> SystemTime;

    /// Returns the UTC calendar date formatted as `YYYY-MM-DD`.
    fn date_ymd(&self) -> String {
        crate::changelog::format_date(self.now_utc())
    }

    /// Returns the UTC timestamp formatted as RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`).
    fn rfc3339_utc(&self) -> String {
        crate::config::gates::format_rfc3339_utc(self.now_utc())
    }
}

/// Real system clock adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// Deterministic clock returning a fixed instant for reproducible tests and previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClock(SystemTime);

impl FixedClock {
    /// Creates a clock fixed at `time`.
    pub fn new(time: SystemTime) -> Self {
        Self(time)
    }

    /// Creates a clock fixed at `secs` seconds after the Unix epoch.
    pub fn from_unix_secs(secs: u64) -> Self {
        Self(UNIX_EPOCH + Duration::from_secs(secs))
    }
}

impl Clock for FixedClock {
    fn now_utc(&self) -> SystemTime {
        self.0
    }
}
