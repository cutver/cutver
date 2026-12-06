//! The plan document's shape: the reserved per-package entry and the serializers that keep the
//! object's keys and their order the contract (#326 S2).
//!
//! The entries the document is built from — the changelog, the manifests and the phases — live here
//! too, so the module that assembles them stays inside the same budget (#288 added a field to it).
//!
//! A sibling file so every module under `crates/cutver-core/src/bump/plan/` stays inside the module
//! budget; the document itself is still assembled by [`super::ReleasePlan`].

use std::path::Path;

use semver::Version;
use serde::ser::SerializeSeq;
use serde::{Serialize, Serializer};

use crate::preflight;

/// One package a multi-package release covers, reserved ahead of the v1.0.0 freeze (#449 S1).
///
/// Nothing populates it yet: workspace package support (#438's second product line) is the only code
/// that will, behind the same optional key. The shape is reserved now because adding a field to a
/// serialized entry stays additive, while changing what the entry means after the freeze does not —
/// and `cutver plan --json` is a document a consumer reads as data.
#[derive(Debug, Serialize)]
pub struct PackagePlan {
    /// The package's declared name.
    pub name: String,
    /// The manifest its version lives in, relative to the workspace root with forward slashes.
    pub manifest: String,
    pub from: String,
    pub to: String,
    /// The tag this package's release would carry.
    pub tag: String,
}

/// A path as the document names it: relative to the workspace root with forward slashes, because a
/// consumer runs inside the checkout and a CI path like `/home/runner/work/…` is not part of the plan.
/// A path that is already relative names the same file and is left alone.
pub(super) fn relative(path: &str, root: &Path) -> String {
    match Path::new(path).strip_prefix(root) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string(),
    }
}

pub(super) fn serialize_version<S: Serializer>(version: &Version, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(version)
}

/// The changelog a release updates, as the document reports it.
#[derive(Debug, Serialize)]
pub struct PlanChangelog {
    pub path: String,
    /// The version the entry the run prepends carries.
    pub prepends: String,
}

/// One manifest the release rewrites.
#[derive(Debug, Serialize)]
pub struct PlanManifest {
    pub path: String,
    pub from: String,
    pub to: String,
}

/// One step of the release, in the order the run performs it.
#[derive(Debug, Serialize)]
pub struct PlanPhase {
    pub name: String,
    /// Whether reaching this phase writes to the workspace, the repository or a remote.
    pub mutates: bool,
    pub steps: Vec<String>,
}

/// The document's `preflight` entries: the name and command a consumer schedules, and whether the
/// invocation skipped it. The timeout stays out — it is the host's own budget, not the plan's.
pub(super) fn serialize_preflight<S: Serializer>(steps: &[preflight::Step], serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct StepJson<'a> {
        name: &'a str,
        command: &'a str,
        skipped: bool,
    }
    let mut seq = serializer.serialize_seq(Some(steps.len()))?;
    for step in steps {
        seq.serialize_element(&StepJson {
            name: &step.name,
            command: &step.command,
            skipped: step.skipped,
        })?;
    }
    seq.end()
}
