//! `check.v1` resolution and read-only dispatch methods on [`PluginManager`] (ADR-0015).

use super::core::PluginManager;
use crate::plugin::dto::{CheckInspectRequest, CheckInspectResponse, CheckPhase};
use crate::plugin::error::PluginError;
use crate::plugin::types::{Capability, PluginCall, PluginName};

impl PluginManager {
    /// Returns all plugins declaring `check.v1` that run in `phase`, sorted deterministically.
    ///
    /// An empty `phases` list subscribes the plugin to all phases (`doctor`, `plan`, `pre_bump`).
    pub fn check_plugins(&self, phase: CheckPhase) -> Vec<&PluginName> {
        let phase_name = phase.as_str();
        let mut matched: Vec<&PluginName> = self
            .configs
            .iter()
            .filter_map(|(name, config)| {
                let has_cap = config.capabilities.contains(&Capability::CheckV1);
                let runs_in_phase = config.phases.is_empty() || config.phases.iter().any(|p| p == phase_name);
                if has_cap && runs_in_phase { Some(name) } else { None }
            })
            .collect();
        matched.sort();
        matched
    }

    /// Returns `true` when the named plugin marks `check.v1` drift as advisory.
    pub fn is_check_advisory(&self, name: &PluginName) -> bool {
        self.configs.get(name).is_some_and(|config| config.advisory)
    }

    /// Dispatches a read-only `check.v1` `inspect` request to the target plugin.
    pub fn dispatch_check_inspect(
        &self,
        name: &PluginName,
        req: &CheckInspectRequest,
    ) -> Result<CheckInspectResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::CheckInspect, req)
    }
}
