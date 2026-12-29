//! `forge.v1` resolution and dispatch methods on [`PluginManager`] (ADR-0014).

use super::core::PluginManager;
use crate::plugin::dto::{
    ForgeSyncNotesRequest, ForgeSyncNotesResponse, ForgeUploadAssetRequest, ForgeUploadAssetResponse,
    ForgeUpsertReleaseRequest, ForgeUpsertReleaseResponse,
};
use crate::plugin::error::PluginError;
use crate::plugin::types::{Capability, PluginCall, PluginName};

impl PluginManager {
    /// Finds the unique plugin declaring capability `forge.v1`.
    pub fn resolve_forge_plugin(&self) -> Result<&PluginName, PluginError> {
        let mut matched: Vec<&PluginName> = self
            .configs
            .iter()
            .filter(|(_name, config)| config.capabilities.contains(&Capability::ForgeV1))
            .map(|(name, _config)| name)
            .collect();

        matched.sort();

        match matched.len() {
            1 => Ok(matched[0]),
            0 => Err(PluginError::NoForgePlugin),
            _ => Err(PluginError::AmbiguousForgePlugin {
                matches: matched.into_iter().cloned().collect(),
            }),
        }
    }

    /// Dispatches a `forge.v1` `upsert_release` request to the target plugin.
    pub fn dispatch_forge_upsert_release(
        &self,
        name: &PluginName,
        req: &ForgeUpsertReleaseRequest,
    ) -> Result<ForgeUpsertReleaseResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::ForgeUpsertRelease, req)
    }

    /// Dispatches a `forge.v1` `sync_notes` request to the target plugin.
    pub fn dispatch_forge_sync_notes(
        &self,
        name: &PluginName,
        req: &ForgeSyncNotesRequest,
    ) -> Result<ForgeSyncNotesResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::ForgeSyncNotes, req)
    }

    /// Dispatches a `forge.v1` `upload_asset` request to the target plugin.
    pub fn dispatch_forge_upload_asset(
        &self,
        name: &PluginName,
        req: &ForgeUploadAssetRequest,
    ) -> Result<ForgeUploadAssetResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::ForgeUploadAsset, req)
    }
}
