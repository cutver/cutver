//! Filesystem port (`WorkspaceFs`) and copy-on-write [`OverlayWorkspaceFs`] for pure in-memory diffs.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::atomic;

/// Writes raw bytes through the `ports::fs` chokepoint (used for temp/rollback artifact writes).
#[cfg(feature = "plugins")]
pub(crate) fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(path, bytes)
}

/// Abstract workspace filesystem boundary enabling atomic writes and dry-run overlays.
pub trait WorkspaceFs: Send + Sync {
    /// Reads the UTF-8 contents of `path`.
    fn read_to_string(&self, path: &Path) -> io::Result<String>;
    /// Returns true if `path` exists in this view of the workspace.
    fn exists(&self, path: &Path) -> bool;
    /// Atomically replaces or creates `path` with `content`.
    fn write_atomic(&self, path: &Path, content: &str) -> Result<(), atomic::Error>;
    /// Removes the file at `path`.
    fn remove_file(&self, path: &Path) -> io::Result<()>;
}

/// Default OS-backed filesystem adapter delegating writes to [`crate::atomic::write_atomic`].
#[derive(Debug, Default, Clone, Copy)]
pub struct OsWorkspaceFs;

impl WorkspaceFs for OsWorkspaceFs {
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        fs::read_to_string(path)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn write_atomic(&self, path: &Path, content: &str) -> Result<(), atomic::Error> {
        atomic::write_atomic(path, content)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }
}

/// Structured file diff produced by [`OverlayWorkspaceFs`] without mutating the backing store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    pub path: PathBuf,
    pub before: Option<String>,
    pub after: Option<String>,
    pub unified: String,
}

/// Copy-on-write overlay capturing mutations in memory for previews and unified diffs.
#[derive(Clone)]
pub struct OverlayWorkspaceFs {
    base: Arc<dyn WorkspaceFs>,
    staged: Arc<Mutex<BTreeMap<PathBuf, Option<String>>>>,
}

impl OverlayWorkspaceFs {
    /// Wraps `base` in an isolated in-memory overlay.
    pub fn new(base: Arc<dyn WorkspaceFs>) -> Self {
        Self {
            base,
            staged: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Returns all staged paths in sorted order.
    pub fn staged_paths(&self) -> Vec<PathBuf> {
        self.staged
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .keys()
            .cloned()
            .collect()
    }

    /// Computes unified diffs for every staged file against the underlying base filesystem.
    pub fn unified_diffs(&self) -> io::Result<Vec<FileDiff>> {
        let entries: Vec<(PathBuf, Option<String>)> = self
            .staged
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        let mut diffs = Vec::with_capacity(entries.len());
        for (path, after) in entries {
            let before = match self.base.read_to_string(&path) {
                Ok(text) => Some(text),
                Err(err) if err.kind() == io::ErrorKind::NotFound => None,
                Err(err) => return Err(err),
            };
            if before == after {
                continue;
            }
            let unified = render_unified_diff(&path, before.as_deref(), after.as_deref());
            diffs.push(FileDiff {
                path,
                before,
                after,
                unified,
            });
        }
        Ok(diffs)
    }
}

impl WorkspaceFs for OverlayWorkspaceFs {
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        let guard = self.staged.lock().unwrap_or_else(|p| p.into_inner());
        match guard.get(path) {
            Some(Some(content)) => Ok(content.clone()),
            Some(None) => Err(io::Error::new(io::ErrorKind::NotFound, "file removed in overlay")),
            None => {
                drop(guard);
                self.base.read_to_string(path)
            }
        }
    }

    fn exists(&self, path: &Path) -> bool {
        let guard = self.staged.lock().unwrap_or_else(|p| p.into_inner());
        match guard.get(path) {
            Some(Some(_)) => true,
            Some(None) => false,
            None => {
                drop(guard);
                self.base.exists(path)
            }
        }
    }

    fn write_atomic(&self, path: &Path, content: &str) -> Result<(), atomic::Error> {
        self.staged
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(path.to_path_buf(), Some(content.to_string()));
        Ok(())
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.staged
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(path.to_path_buf(), None);
        Ok(())
    }
}

fn render_unified_diff(path: &Path, before: Option<&str>, after: Option<&str>) -> String {
    let display = path.to_string_lossy().replace('\\', "/");
    let old_label = if before.is_some() {
        format!("a/{display}")
    } else {
        "/dev/null".to_string()
    };
    let new_label = if after.is_some() {
        format!("b/{display}")
    } else {
        "/dev/null".to_string()
    };
    let old_lines: Vec<&str> = before.map(|s| s.lines().collect()).unwrap_or_default();
    let new_lines: Vec<&str> = after.map(|s| s.lines().collect()).unwrap_or_default();

    let (prefix, old_tail, new_tail) = trim_common_prefix(&old_lines, &new_lines);
    let (old_mid, new_mid, _suffix) = trim_common_suffix(old_tail, new_tail);

    let mut out = format!("--- {old_label}\n+++ {new_label}\n");
    let old_start = if old_mid.is_empty() && prefix == 0 {
        0
    } else {
        prefix + 1
    };
    let new_start = if new_mid.is_empty() && prefix == 0 {
        0
    } else {
        prefix + 1
    };
    out.push_str(&format!(
        "@@ -{old_start},{} +{new_start},{} @@\n",
        old_mid.len(),
        new_mid.len()
    ));
    for line in old_mid {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    for line in new_mid {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn trim_common_prefix<'a>(old: &'a [&str], new: &'a [&str]) -> (usize, &'a [&'a str], &'a [&'a str]) {
    let common = old.iter().zip(new.iter()).take_while(|(a, b)| a == b).count();
    (common, &old[common..], &new[common..])
}

fn trim_common_suffix<'a>(old: &'a [&str], new: &'a [&str]) -> (&'a [&'a str], &'a [&'a str], usize) {
    let common = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (&old[..old.len() - common], &new[..new.len() - common], common)
}
