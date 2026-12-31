//! Centralized `CutverEngine` facade unifying ports, locks, digests, policies, and events (ADR-0023).
//!
//! CLI, `cutver-mcp`, and `cutver-app` (`cutver-host`) share this single synchronous facade;
//! async hosts execute calls inside `spawn_blocking` and inject a broadcast [`crate::ports::EventSink`].

#![forbid(unsafe_code)]

pub mod policy_eval;

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use semver::Version;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::bump::{self, BumpLevel, DoctorFixOutcome};
use crate::config::{Config, ManifestKind, VersioningMode};
use crate::contract::{
    CancellationToken, DoctorReport, EngineEvent, EventEnvelope, ReleaseDocument, RunId, RunPhase, VersionDriftJson,
};
use crate::manifest;
use crate::ports::{
    AuthorizationError, AuthorizedPlan, EnginePorts, FileDiff, LockError, OverlayWorkspaceFs, PlannedAction,
    WorkspaceFs,
};

pub use policy_eval::{EnginePolicyReport, FreezeWindow, PolicyContext, PolicyEngine, PolicyRules};

/// Unified recoverable error returned by [`CutverEngine`] operations.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Bump(Box<bump::Error>),
    #[error(transparent)]
    Git(#[from] crate::git::Error),
    #[error(transparent)]
    Manifest(#[from] manifest::Error),
    #[error(transparent)]
    Lock(#[from] LockError),
    #[error(transparent)]
    Authorization(#[from] AuthorizationError),
    #[error("policy refused execution: {0}")]
    PolicyRefused(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Serialization(#[from] serde_json::Error),
}

impl From<bump::Error> for EngineError {
    fn from(err: bump::Error) -> Self {
        Self::Bump(Box::new(err))
    }
}

/// Serialized release plan snapshot bound to a cryptographic [`crate::ports::PlanDigest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleasePlanSnapshot {
    pub head_sha: String,
    pub target_tag: String,
    pub plan_json: String,
}

/// Centralized, runtime-agnostic Cutver platform engine facade.
pub struct CutverEngine {
    ports: EnginePorts,
    policies: PolicyEngine,
    seq: AtomicU64,
}

impl CutverEngine {
    /// Constructs an engine backed by real OS ports and default (permissive) policies.
    pub fn system() -> Self {
        Self::new(EnginePorts::system(), PolicyEngine::default())
    }

    /// Constructs an engine with injected hexagonal ports and policy rules.
    pub fn new(ports: EnginePorts, policies: PolicyEngine) -> Self {
        Self {
            ports,
            policies,
            seq: AtomicU64::new(1),
        }
    }

    /// Returns a reference to the injected port bundle.
    pub fn ports(&self) -> &EnginePorts {
        &self.ports
    }

    /// Evaluates configured `[policy]` rules against `ctx` without performing I/O.
    pub fn check_policies(&self, ctx: &PolicyContext) -> EnginePolicyReport {
        self.policies.evaluate(ctx)
    }

    /// Computes a read-only release plan and binds it to a canonical SHA-256 [`crate::ports::PlanDigest`].
    pub fn plan_release(
        &self,
        config: &Config,
        level: BumpLevel,
        channel: Option<crate::semver_bump::Channel>,
        package: Option<&str>,
        cancel: Option<&CancellationToken>,
    ) -> Result<PlannedAction<ReleasePlanSnapshot>, EngineError> {
        let run_id = self.next_run_id("plan");
        let repo = repo_key(&config.root_dir);
        self.emit(
            &run_id,
            &repo,
            RunPhase::LoadConfig,
            EngineEvent::RunStarted {
                operation: "release.plan".into(),
            },
        );
        ensure_not_cancelled(cancel)?;
        self.emit(
            &run_id,
            &repo,
            RunPhase::ComputePlan,
            EngineEvent::PhaseChanged {
                phase: RunPhase::ComputePlan,
            },
        );

        let date = self.ports.clock.date_ymd();
        let plan = bump::plan::read_only_for_package(config, level, &[], false, channel, package, &date)?;
        let plan_json = serde_json::to_string(&plan)?;
        let snapshot = ReleasePlanSnapshot {
            head_sha: plan.commit.clone(),
            target_tag: plan.tag.clone(),
            plan_json: plan_json.clone(),
        };
        let planned = PlannedAction::new(
            "release.plan",
            config.root_dir.clone(),
            snapshot.head_sha.clone(),
            plan_json.as_bytes(),
            snapshot,
        );
        self.emit(
            &run_id,
            &repo,
            RunPhase::ComputePlan,
            EngineEvent::PlanComputed {
                digest: planned.digest().to_string(),
                tag: planned.payload().target_tag.clone(),
            },
        );
        self.emit(
            &run_id,
            &repo,
            RunPhase::Finished,
            EngineEvent::RunFinished {
                ok: true,
                summary: planned.payload().target_tag.clone(),
            },
        );
        Ok(planned)
    }

    /// Executes an authorized release plan after locking the repository and re-verifying `HEAD`.
    pub fn apply_release(
        &self,
        config: &Config,
        authorized: AuthorizedPlan<ReleasePlanSnapshot>,
        level: BumpLevel,
        dry_run: bool,
        cancel: Option<&CancellationToken>,
    ) -> Result<ReleaseDocument, EngineError> {
        let run_id = self.next_run_id("apply");
        let repo = repo_key(&config.root_dir);
        self.emit(
            &run_id,
            &repo,
            RunPhase::Apply,
            EngineEvent::RunStarted {
                operation: "release.apply".into(),
            },
        );
        ensure_not_cancelled(cancel)?;

        let canonical_root = config
            .root_dir
            .canonicalize()
            .unwrap_or_else(|_| config.root_dir.clone());
        let _lock = self.ports.locks.try_acquire(canonical_root, "release.apply")?;
        let current_head = self.ports.git.rev_parse(&config.root_dir, "HEAD")?;
        let (snapshot, binding) = authorized.into_inner();
        if !binding.head_sha.eq_ignore_ascii_case(&current_head) {
            return Err(AuthorizationError::HeadDrifted {
                planned: binding.head_sha,
                current: current_head,
            }
            .into());
        }

        let date = self.ports.clock.date_ymd();
        let summary = bump::run_for_package(config, level, dry_run, &[], false, false, None, None, &date)?;
        let doc = ReleaseDocument::from_summary(&summary);
        self.emit(
            &run_id,
            &repo,
            RunPhase::Finished,
            EngineEvent::RunFinished {
                ok: true,
                summary: snapshot.target_tag,
            },
        );
        Ok(doc)
    }

    /// Runs a read-only workspace diagnosis returning the canonical [`DoctorReport`].
    pub fn doctor(&self, config: &Config) -> Result<DoctorReport, EngineError> {
        let run_id = self.next_run_id("doctor");
        let repo = repo_key(&config.root_dir);
        self.emit(
            &run_id,
            &repo,
            RunPhase::LoadConfig,
            EngineEvent::RunStarted {
                operation: "doctor".into(),
            },
        );

        let diagnosis = bump::doctor_full(config)?;
        let version_drift: Vec<VersionDriftJson> = diagnosis
            .version_drift
            .iter()
            .map(|d| VersionDriftJson::from_drift(d, Some(&config.root_dir)))
            .collect();
        let report = DoctorReport::new(version_drift, None, None);
        self.emit(
            &run_id,
            &repo,
            RunPhase::Finished,
            EngineEvent::RunFinished {
                ok: report.ok,
                summary: "doctor complete".into(),
            },
        );
        Ok(report)
    }

    /// Applies transactional `doctor --fix` remediation under the exclusive [`crate::ports::WorkspaceLock`].
    pub fn doctor_fix(&self, config: &Config, dry_run: bool) -> Result<DoctorFixOutcome, EngineError> {
        let run_id = self.next_run_id("doctor-fix");
        let repo = repo_key(&config.root_dir);
        self.emit(
            &run_id,
            &repo,
            RunPhase::Apply,
            EngineEvent::RunStarted {
                operation: "doctor.fix".into(),
            },
        );

        let canonical_root = config
            .root_dir
            .canonicalize()
            .unwrap_or_else(|_| config.root_dir.clone());
        let _lock = self.ports.locks.try_acquire(canonical_root, "doctor.fix")?;
        let outcome = bump::doctor_fix(config, dry_run)?;
        self.emit(
            &run_id,
            &repo,
            RunPhase::Finished,
            EngineEvent::RunFinished {
                ok: outcome.remaining_drift.is_empty(),
                summary: format!("fixed {}", outcome.fixed.len()),
            },
        );
        Ok(outcome)
    }

    /// Computes in-memory unified diffs for updating manifests to `target_version` without writing disk.
    pub fn manifest_diff(
        &self,
        config: &Config,
        target_version: &Version,
        package: Option<&str>,
    ) -> Result<Vec<FileDiff>, EngineError> {
        let overlay = OverlayWorkspaceFs::new(Arc::clone(&self.ports.fs));
        for manifest_entry in &config.manifest {
            if matches!(manifest_entry.kind, ManifestKind::Template { .. }) {
                continue;
            }
            if let Some(pkg) = package
                && manifest_entry.package.as_deref() != Some(pkg)
            {
                continue;
            }
            if package.is_none() && config.manifest_versioning(manifest_entry) != VersioningMode::Lockstep {
                continue;
            }
            let editor = manifest::editor_for(manifest_entry)?;
            let full_path = config.root_dir.join(manifest_entry.path.as_path());
            let before = overlay.read_to_string(&full_path)?;
            if editor.inherits_workspace_version(&before)? {
                continue;
            }
            let after = editor.write_version(&before, target_version)?;
            let _ = overlay.write_atomic(&full_path, &after);
        }
        Ok(overlay.unified_diffs()?)
    }

    fn next_run_id(&self, prefix: &str) -> RunId {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        RunId::parse(&format!("{prefix}-{n}")).unwrap_or_else(|_| RunId::parse("run-0").expect("static RunId"))
    }

    fn emit(&self, run_id: &RunId, repo: &str, phase: RunPhase, event: EngineEvent) {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        let ts = self.ports.clock.rfc3339_utc();
        self.ports
            .events
            .emit(EventEnvelope::new(run_id.clone(), seq, ts, repo, phase, event));
    }
}

fn ensure_not_cancelled(cancel: Option<&CancellationToken>) -> Result<(), EngineError> {
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        return Err(EngineError::Cancelled);
    }
    Ok(())
}

fn repo_key(root: &Path) -> String {
    root.to_string_lossy().replace('\\', "/")
}
