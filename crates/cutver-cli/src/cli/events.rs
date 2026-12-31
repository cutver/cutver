//! Opt-in `--events jsonl` projection writing [`EventEnvelope`] lines to stderr (ADR-0023).
//!
//! Keeps `--json` stdout completely untouched while letting CI logs, scripts, and external hosts
//! consume ordered real-time lifecycle events from stderr.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cli::args::EventsFormat;
use crate::contract::{EventEnvelope, EventSink, NoopEventSink};

static JSONL_ENABLED: AtomicBool = AtomicBool::new(false);

/// Records whether this invocation requested structured event streaming on stderr.
pub fn select(format: Option<EventsFormat>) {
    JSONL_ENABLED.store(matches!(format, Some(EventsFormat::Jsonl)), Ordering::Relaxed);
}

/// Returns true when `--events jsonl` is active for this invocation.
pub fn is_jsonl() -> bool {
    JSONL_ENABLED.load(Ordering::Relaxed)
}

/// Returns the active [`EventSink`] for engine invocations (`stderr` JSONL or silent no-op).
pub fn sink() -> Arc<dyn EventSink> {
    if is_jsonl() {
        Arc::new(StderrJsonlEventSink)
    } else {
        Arc::new(NoopEventSink)
    }
}

/// Writes each [`EventEnvelope`] as one compact JSON line to stderr.
#[derive(Debug, Default, Clone, Copy)]
pub struct StderrJsonlEventSink;

impl EventSink for StderrJsonlEventSink {
    fn emit(&self, envelope: EventEnvelope) {
        if let Ok(line) = serde_json::to_string(&envelope) {
            eprintln!("{line}");
        }
    }
}
