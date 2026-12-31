//! `publish.v1` resolution and dispatch methods on [`PluginManager`] (ADR-0016).

use super::core::PluginManager;
use crate::plugin::dto::{PublishPluginRequest, PublishPluginResponse};
use crate::plugin::error::PluginError;
use crate::plugin::types::{Capability, PluginCall, PluginName};

impl PluginManager {
    /// Returns all plugins declaring `publish.v1`, sorted deterministically.
    pub fn publish_plugins(&self) -> Vec<&PluginName> {
        let mut matched: Vec<&PluginName> = self
            .configs
            .iter()
            .filter_map(|(name, config)| config.capabilities.contains(&Capability::PublishV1).then_some(name))
            .collect();
        matched.sort();
        matched
    }

    /// Dispatches a read-only `publish.v1` `verify` request to the target plugin.
    pub fn dispatch_publish_verify(
        &self,
        name: &PluginName,
        req: &PublishPluginRequest,
    ) -> Result<PublishPluginResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::PublishVerify, req)
    }

    /// Dispatches a local-only `publish.v1` `dry_run` request to the target plugin.
    pub fn dispatch_publish_dry_run(
        &self,
        name: &PluginName,
        req: &PublishPluginRequest,
    ) -> Result<PublishPluginResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::PublishDryRun, req)
    }

    /// Dispatches a `publish.v1` `publish` request to the target plugin.
    pub fn dispatch_publish_execute(
        &self,
        name: &PluginName,
        req: &PublishPluginRequest,
    ) -> Result<PublishPluginResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::PublishExecute, req)
    }
}
