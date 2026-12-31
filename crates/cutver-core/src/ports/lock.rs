//! Cross-process, non-blocking per-repository lock promoted from `cutver-mcp` (ADR-0023, Pillar I.3).
//!
//! Lock files live outside the repository under `<temp_dir>/cutver-workspace-locks/` so working
//! trees stay clean and OS kernels release held locks automatically on crash or exit.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use thiserror::Error;

/// Default subdirectory under the OS temp directory holding per-repository lock files.
pub const DEFAULT_LOCK_SUBDIR: &str = "cutver-workspace-locks";

/// Failure returned when a mutating operation cannot acquire an exclusive repository lock.
#[derive(Debug, Error)]
pub enum LockError {
    #[error("operation '{operation}' refused: repository '{}' is busy", root.display())]
    Busy { operation: String, root: PathBuf },
    #[error("operation '{operation}' failed acquiring lock '{}' for '{}': {source}", path.display(), root.display())]
    Io {
        operation: String,
        root: PathBuf,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Thread-safe, cross-process lock coordinator keyed by canonical repository root.
#[derive(Debug, Clone)]
pub struct WorkspaceLock {
    active: Arc<Mutex<HashSet<PathBuf>>>,
    lock_dir: PathBuf,
}

impl Default for WorkspaceLock {
    fn default() -> Self {
        Self::with_lock_dir(std::env::temp_dir().join(DEFAULT_LOCK_SUBDIR))
    }
}

/// RAII guard holding both the in-process slot and OS file lock until dropped.
#[derive(Debug)]
pub struct WorkspaceLockGuard {
    active: Arc<Mutex<HashSet<PathBuf>>>,
    root: PathBuf,
    lock_file: Option<File>,
}

impl WorkspaceLock {
    /// Constructs a lock coordinator storing OS lock files in `lock_dir`.
    pub fn with_lock_dir(lock_dir: PathBuf) -> Self {
        Self {
            active: Arc::new(Mutex::new(HashSet::new())),
            lock_dir,
        }
    }

    /// Returns the OS lock file path for `canonical_root`.
    pub fn lock_path(&self, canonical_root: &Path) -> PathBuf {
        self.lock_dir.join(format!("{}.lock", digest_root(canonical_root)))
    }

    /// Attempts a non-blocking exclusive lock for `operation` on `canonical_root`.
    pub fn try_acquire(&self, canonical_root: PathBuf, operation: &str) -> Result<WorkspaceLockGuard, LockError> {
        {
            let mut guard = self.active.lock().unwrap_or_else(|p| p.into_inner());
            if !guard.insert(canonical_root.clone()) {
                return Err(LockError::Busy {
                    operation: operation.to_string(),
                    root: canonical_root,
                });
            }
        }
        let mut handle = WorkspaceLockGuard {
            active: Arc::clone(&self.active),
            root: canonical_root,
            lock_file: None,
        };
        let path = self.lock_path(&handle.root);
        let file = acquire_os_lock(&self.lock_dir, &path, &handle.root, operation)?;
        handle.lock_file = Some(file);
        Ok(handle)
    }

    /// Returns true if `canonical_root` is currently locked by this coordinator.
    pub fn is_locked(&self, canonical_root: &Path) -> bool {
        self.active
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(canonical_root)
    }
}

impl Drop for WorkspaceLockGuard {
    fn drop(&mut self) {
        if let Some(file) = self.lock_file.take() {
            let _ = file.unlock();
            drop(file);
        }
        let mut guard = self.active.lock().unwrap_or_else(|p| p.into_inner());
        guard.remove(&self.root);
    }
}

fn acquire_os_lock(lock_dir: &Path, lock_path: &Path, root: &Path, operation: &str) -> Result<File, LockError> {
    fs::create_dir_all(lock_dir).map_err(|source| LockError::Io {
        operation: operation.to_string(),
        root: root.to_path_buf(),
        path: lock_path.to_path_buf(),
        source,
    })?;
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|source| LockError::Io {
            operation: operation.to_string(),
            root: root.to_path_buf(),
            path: lock_path.to_path_buf(),
            source,
        })?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(LockError::Busy {
            operation: operation.to_string(),
            root: root.to_path_buf(),
        }),
        Err(TryLockError::Error(source)) => Err(LockError::Io {
            operation: operation.to_string(),
            root: root.to_path_buf(),
            path: lock_path.to_path_buf(),
            source,
        }),
    }
}

/// Deterministic 128-bit FNV-1a digest mapping a canonical repository path to a flat filename.
fn digest_root(canonical_root: &Path) -> String {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    for &byte in canonical_root.as_os_str().as_encoded_bytes() {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:032x}")
}
