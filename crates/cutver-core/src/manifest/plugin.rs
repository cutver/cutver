use std::sync::Arc;

use semver::Version;

use crate::manifest::{Error, ManifestEditor};
use crate::plugin::dto::{
    ManifestReadDependenciesRequest, ManifestReadLockfileRequest, ManifestReadRequest, ManifestWriteDependencyRequest,
    ManifestWriteRequest,
};
use crate::plugin::manager::PluginManager;
use crate::plugin::types::{PluginName, PluginOperation};
use crate::workspace::{DeclaredDependencies, DeclaredDependency, DependencyKind, LockfileEntry};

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

    fn read_dependencies(&self, content: &str) -> Result<Option<DeclaredDependencies>, Error> {
        if !self.supports_operation(PluginOperation::ReadDependencies) {
            return Ok(None);
        }
        let req = ManifestReadDependenciesRequest {
            path: self.path.clone(),
            content: content.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_read_dependencies(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;
        Ok(Some(DeclaredDependencies {
            package_id: res.package_id,
            dependencies: res
                .dependencies
                .into_iter()
                .map(|dep| DeclaredDependency {
                    name: dep.name,
                    requirement: dep.requirement,
                    kind: dep.kind,
                    optional: dep.optional,
                    path: dep.path,
                })
                .collect(),
        }))
    }

    fn write_dependency_requirement(
        &self,
        content: &str,
        dependency: &str,
        kind: DependencyKind,
        current_requirement: &str,
        next_requirement: &str,
    ) -> Result<String, Error> {
        if !self.supports_operation(PluginOperation::WriteDependencyRequirement) {
            return Err(Error::UnsupportedWorkspaceOperation {
                operation: "write_dependency_requirement",
            });
        }
        let req = ManifestWriteDependencyRequest {
            path: self.path.clone(),
            content: content.to_string(),
            dependency: dependency.to_string(),
            kind,
            current_requirement: current_requirement.to_string(),
            next_requirement: next_requirement.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_write_dependency_requirement(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;
        Ok(res.content)
    }

    fn lockfile_paths(&self) -> Vec<String> {
        if !self.supports_operation(PluginOperation::ReadLockfile) {
            return Vec::new();
        }
        self.manager
            .config(&self.plugin_name)
            .map(|cfg| cfg.lockfiles.clone())
            .unwrap_or_default()
    }

    fn read_lockfile(&self, content: &str) -> Result<Option<Vec<LockfileEntry>>, Error> {
        if !self.supports_operation(PluginOperation::ReadLockfile) {
            return Ok(None);
        }
        let req = ManifestReadLockfileRequest {
            path: self.path.clone(),
            content: content.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_read_lockfile(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;
        Ok(Some(
            res.entries
                .into_iter()
                .map(|entry| LockfileEntry {
                    package: entry.package,
                    version: entry.version,
                    local: entry.local,
                })
                .collect(),
        ))
    }
}

impl PluginManifestEditor {
    fn supports_operation(&self, operation: PluginOperation) -> bool {
        self.manager
            .config(&self.plugin_name)
            .is_some_and(|cfg| cfg.supports_operation(operation))
    }
}

#[cfg(test)]
mod tests;
