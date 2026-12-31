//! Synchronous, zero-`tokio` real-time event contract for Cutver (ADR-0023, ADR-0024).
//!
//! Async hosts (`cutver-host` for Tauri IPC or Axum SSE) run `cutver-core` inside
//! `spawn_blocking` and inject a lock-free broadcast sink implementing [`EventSink`].

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cutver_macros::{CutverDomainType, CutverEvent};
use serde::{Deserialize, Serialize};

use super::SCHEMA_VERSION;

/// Validated non-empty identifier correlating all events from a single engine run.
#[derive(Debug, Clone, PartialEq, Eq, Hash, CutverDomainType)]
pub struct RunId(String);

impl RunId {
    /// Parses and validates a non-empty, whitespace-free run identifier.
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return Err("run_id must be non-empty and contain no whitespace");
        }
        Ok(Self(trimmed.to_string()))
    }
}

/// Backpressure tier governing event retention across reconnects (ADR-0023).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventTier {
    /// Never dropped; updates the host `RunState` snapshot for reconnects.
    Lifecycle,
    /// High-volume output lines eligible for bounded ring-buffer backpressure.
    Stream,
}

/// Execution phase reported on every [`EventEnvelope`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPhase {
    LoadConfig,
    InspectGit,
    ComputePlan,
    Preflight,
    AwaitAuth,
    Apply,
    Hooks,
    Git,
    Publish,
    Rollback,
    Finished,
}

/// Tagged engine lifecycle and streaming events derived via `#[derive(CutverEvent)]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, CutverEvent)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EngineEvent {
    #[cutver(tier = "lifecycle", phase = "load_config")]
    RunStarted { operation: String },
    #[cutver(tier = "lifecycle", phase = "compute_plan")]
    PhaseChanged { phase: RunPhase },
    #[cutver(tier = "lifecycle", phase = "apply")]
    StepProgress { step: String, detail: String },
    #[cutver(tier = "lifecycle", phase = "compute_plan")]
    PlanComputed { digest: String, tag: String },
    #[cutver(tier = "lifecycle", phase = "apply")]
    Warning { message: String },
    #[cutver(tier = "stream", phase = "hooks")]
    ProcessOutput { stream: String, line: String },
    #[cutver(tier = "lifecycle", phase = "rollback")]
    RollbackTriggered { reason: String },
    #[cutver(tier = "lifecycle", phase = "finished")]
    RunFinished { ok: bool, summary: String },
}

/// Canonical ordered envelope emitted by [`EventSink`] implementations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEnvelope {
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    pub run_id: RunId,
    pub seq: u64,
    pub ts: String,
    pub repo: String,
    pub tier: EventTier,
    pub phase: RunPhase,
    pub event: EngineEvent,
}

impl EventEnvelope {
    /// Wraps an [`EngineEvent`] in the current [`SCHEMA_VERSION`] envelope.
    pub fn new(
        run_id: RunId,
        seq: u64,
        ts: impl Into<String>,
        repo: impl Into<String>,
        phase: RunPhase,
        event: EngineEvent,
    ) -> Self {
        let tier = match event.tier_str() {
            "stream" => EventTier::Stream,
            _ => EventTier::Lifecycle,
        };
        Self {
            schema_version: SCHEMA_VERSION,
            run_id,
            seq,
            ts: ts.into(),
            repo: repo.into(),
            tier,
            phase,
            event,
        }
    }
}

/// Cooperative cancellation signal checked between phases and wired to child process groups.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    /// Creates an active (non-cancelled) token.
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// Signals cancellation across all cloned handles.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Returns true once [`Self::cancel`] has been called on any handle.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Synchronous, runtime-agnostic sink receiving structured engine events.
pub trait EventSink: Send + Sync {
    /// Emits a single ordered [`EventEnvelope`].
    fn emit(&self, envelope: EventEnvelope);
}

/// Default silent sink used when no observer is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopEventSink;

impl EventSink for NoopEventSink {
    fn emit(&self, _envelope: EventEnvelope) {}
}

/// In-memory sink used by unit tests and embedded previews.
#[derive(Debug, Default, Clone)]
pub struct VecEventSink(Arc<Mutex<Vec<EventEnvelope>>>);

impl VecEventSink {
    /// Creates an empty recording sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded envelopes in emission order.
    pub fn events(&self) -> Vec<EventEnvelope> {
        self.0.lock().map(|guard| guard.clone()).unwrap_or_default()
    }
}

impl EventSink for VecEventSink {
    fn emit(&self, envelope: EventEnvelope) {
        if let Ok(mut guard) = self.0.lock() {
            guard.push(envelope);
        }
    }
}
