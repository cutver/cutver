//! Consolidated hexagonal ports, `WorkspaceLock`, and `PlanDigest` type-state (ADR-0023).

#![forbid(unsafe_code)]

pub mod auth;
pub mod clock;
pub mod fs;
pub mod lock;
pub mod process;
pub mod remote;
pub mod secrets;

use std::sync::Arc;

pub use auth::{AuthorizationError, AuthorizedPlan, PlanBinding, PlanDigest, PlannedAction};
pub use clock::{Clock, FixedClock, SystemClock};
pub use fs::{FileDiff, OsWorkspaceFs, OverlayWorkspaceFs, WorkspaceFs};
pub use lock::{DEFAULT_LOCK_SUBDIR, LockError, WorkspaceLock, WorkspaceLockGuard};
pub use process::{OsProcessExecutor, ProcessExecutor, ProcessResult, ProcessSpec};
pub use remote::{
    ForgePort, ForgeReleaseRequest, ForgeReleaseResult, PublishArtifactRequest, PublishArtifactResult, PublisherPort,
    UnconfiguredForgePort, UnconfiguredPublisherPort,
};
pub use secrets::{EnvSecretProvider, SecretProvider, SecretValue, StaticSecretProvider};

pub use crate::attest::{AttestationSigner, AttestationVerifier, TrustRootProvider};
pub use crate::contract::{CancellationToken, EngineEvent, EventEnvelope, EventSink, NoopEventSink, VecEventSink};
pub use crate::git::{GitCliAdapter, GitPort, GitReader, GitWriter, HybridGitAdapter};
pub use crate::manifest::ManifestEditor;
pub use crate::plugin::PluginDriver;
#[cfg(feature = "plugins")]
pub use crate::plugin::registry::Transport;

/// Bundle of runtime ports injected into `CutverEngine` (ADR-0023).
#[derive(Clone)]
pub struct EnginePorts {
    pub fs: Arc<dyn WorkspaceFs>,
    pub clock: Arc<dyn Clock>,
    pub git: Arc<dyn GitPort>,
    pub process: Arc<dyn ProcessExecutor>,
    pub secrets: Arc<dyn SecretProvider>,
    pub events: Arc<dyn EventSink>,
    pub locks: Arc<WorkspaceLock>,
}

impl EnginePorts {
    /// Constructs default OS-backed ports with a silent event sink and empty env allowlist.
    pub fn system() -> Self {
        Self {
            fs: Arc::new(OsWorkspaceFs),
            clock: Arc::new(SystemClock),
            git: Arc::new(GitCliAdapter),
            process: Arc::new(OsProcessExecutor),
            secrets: Arc::new(EnvSecretProvider::with_allowlist(std::iter::empty())),
            events: Arc::new(NoopEventSink),
            locks: Arc::new(WorkspaceLock::default()),
        }
    }

    #[must_use]
    pub fn with_fs(mut self, fs: Arc<dyn WorkspaceFs>) -> Self {
        self.fs = fs;
        self
    }

    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    #[must_use]
    pub fn with_git(mut self, git: Arc<dyn GitPort>) -> Self {
        self.git = git;
        self
    }

    #[must_use]
    pub fn with_process(mut self, process: Arc<dyn ProcessExecutor>) -> Self {
        self.process = process;
        self
    }

    #[must_use]
    pub fn with_secrets(mut self, secrets: Arc<dyn SecretProvider>) -> Self {
        self.secrets = secrets;
        self
    }

    #[must_use]
    pub fn with_events(mut self, events: Arc<dyn EventSink>) -> Self {
        self.events = events;
        self
    }

    #[must_use]
    pub fn with_locks(mut self, locks: Arc<WorkspaceLock>) -> Self {
        self.locks = locks;
        self
    }
}
