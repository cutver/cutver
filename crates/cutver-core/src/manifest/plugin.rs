use std::sync::Arc;

use semver::Version;

use crate::manifest::{Error, ManifestEditor};
use crate::plugin::dto::{ManifestReadRequest, ManifestWriteRequest};
use crate::plugin::manager::PluginManager;
use crate::plugin::types::PluginName;

/// Manifest editor implementation backed by a plugin implementing capability `manifest.v1`.
#[derive(Debug)]
pub struct PluginManifestEditor {
    plugin_name: PluginName,
    path: String,
    manager: Arc<PluginManager>,
}

impl PluginManifestEditor {
    pub fn new(plugin_name: PluginName, path: String, manager: Arc<PluginManager>) -> Self {
        Self {
            plugin_name,
            path,
            manager,
        }
    }
}

impl ManifestEditor for PluginManifestEditor {
    fn read_version(&self, content: &str) -> Result<Version, Error> {
        let req = ManifestReadRequest {
            path: self.path.clone(),
            content: content.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_read(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;

        Version::parse(&res.version).map_err(|e| Error::InvalidVersion(res.version, e))
    }

    fn write_version(&self, content: &str, version: &Version) -> Result<String, Error> {
        let current_version = self.read_version(content)?.to_string();
        let req = ManifestWriteRequest {
            path: self.path.clone(),
            content: content.to_string(),
            current_version,
            next_version: version.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_write(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;

        Ok(res.content)
    }
}

#[cfg(test)]
mod tests;
