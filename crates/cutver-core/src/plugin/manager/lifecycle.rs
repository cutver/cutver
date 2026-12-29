//! Extended `lifecycle.v1` dispatchers on [`PluginManager`] (ADR-0019).

use super::core::PluginManager;
use crate::plugin::dto::{
    PostCommitPayload, PostNotesSyncPayload, PostPromotePayload, PostPushPayload, PostTagPayload, PreBumpResponse,
    PrePromotePayload, PrePublishPayload, PublishFailedPayload, RollbackPayload,
};
use crate::plugin::error::PluginError;
use crate::plugin::types::{PluginCall, PluginName};

impl PluginManager {
    pub fn dispatch_post_commit(&self, name: &PluginName, payload: &PostCommitPayload) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::PostCommit, payload)?;
        Ok(())
    }

    pub fn dispatch_pre_publish(
        &self,
        name: &PluginName,
        payload: &PrePublishPayload,
    ) -> Result<PreBumpResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::PrePublish, payload)
    }

    pub fn dispatch_post_tag(&self, name: &PluginName, payload: &PostTagPayload) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::PostTag, payload)?;
        Ok(())
    }

    pub fn dispatch_post_push(&self, name: &PluginName, payload: &PostPushPayload) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::PostPush, payload)?;
        Ok(())
    }

    pub fn dispatch_pre_promote(
        &self,
        name: &PluginName,
        payload: &PrePromotePayload,
    ) -> Result<PreBumpResponse, PluginError> {
        self.dispatch_raw(name, PluginCall::PrePromote, payload)
    }

    pub fn dispatch_post_promote(&self, name: &PluginName, payload: &PostPromotePayload) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::PostPromote, payload)?;
        Ok(())
    }

    pub fn dispatch_post_notes_sync(
        &self,
        name: &PluginName,
        payload: &PostNotesSyncPayload,
    ) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::PostNotesSync, payload)?;
        Ok(())
    }

    pub fn dispatch_rollback(&self, name: &PluginName, payload: &RollbackPayload) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::Rollback, payload)?;
        Ok(())
    }

    pub fn dispatch_publish_failed(
        &self,
        name: &PluginName,
        payload: &PublishFailedPayload,
    ) -> Result<(), PluginError> {
        let _: serde_json::Value = self.dispatch_raw(name, PluginCall::PublishFailed, payload)?;
        Ok(())
    }
}
