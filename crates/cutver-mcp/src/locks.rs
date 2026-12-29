//! Per-repository non-blocking lock table for mutating MCP operations (`#324` T6, S6, Pillar I.3).
//!
//! Every mutating tool canonicalizes its explicit `root` once and attempts a non-blocking lock
//! acquisition before planning, elicitation, or execution:
//! - A second mutating call targeting the same canonical repository root — whether in the same
//!   server process or in a separate `cutver-mcp` process on the same host — immediately receives
//!   a typed `busy` refusal instead of queueing behind an active release.
//! - Calls targeting distinct canonical roots acquire independent entries and proceed in parallel.
//! - Read-only tools never acquire this lock and are never blocked by active mutations.
//! - Cross-process locks use OS file locks (`std::fs::File::try_lock()`) stored outside the
//!   repository under `<temp_dir>/cutver-mcp-locks/`, so repository working trees stay clean and
//!   the OS kernel releases the lock automatically if a process exits or crashes.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::runner::ContractError;

/// Subdirectory under `std::env::temp_dir()` holding per-repository OS lock files.
pub const DEFAULT_LOCK_SUBDIR: &str = "cutver-mcp-locks";

/// Returns the default directory used to store per-repository OS lock files.
pub fn default_lock_dir() -> PathBuf {
    std::env::temp_dir().join(DEFAULT_LOCK_SUBDIR)
}

/// Thread-safe, cross-process lock table of canonical repository roots currently executing a
/// mutating tool.
#[derive(Debug, Clone)]
pub struct RootLocks {
    active: Arc<Mutex<HashSet<PathBuf>>>,
    lock_dir: PathBuf,
}

impl Default for RootLocks {
    fn default() -> Self {
        Self::with_lock_dir(default_lock_dir())
    }
}

/// RAII guard holding both the in-process entry and the OS file lock for one canonical
/// repository root until dropped.
#[derive(Debug)]
pub struct RootGuard {
    active: Arc<Mutex<HashSet<PathBuf>>>,
    root: PathBuf,
    lock_file: Option<File>,
}

impl RootLocks {
    /// Constructs a lock table storing OS lock files under `lock_dir`.
    pub fn with_lock_dir(lock_dir: PathBuf) -> Self {
        Self {
            active: Arc::new(Mutex::new(HashSet::new())),
            lock_dir,
        }
    }

    /// Returns the OS lock file path corresponding to `canonical_root`.
    pub fn lock_path(&self, canonical_root: &Path) -> PathBuf {
        self.lock_dir.join(format!("{}.lock", digest_root(canonical_root)))
    }

    /// Attempts a non-blocking in-process and cross-process lock on `canonical_root`. Returns a
    /// typed `busy` refusal when another mutating operation is already active on the same
    /// canonical repository, or `lock_error` when the OS lock file cannot be created or locked.
    pub fn try_acquire(&self, canonical_root: PathBuf, tool: &str) -> Result<RootGuard, ContractError> {
        {
            let mut guard = self.active.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if !guard.insert(canonical_root.clone()) {
                return Err(busy_error(tool, &canonical_root));
            }
        }

        // Hold the in-process slot inside `RootGuard` before touching the filesystem so any error
        // or panic while acquiring the OS lock rolls back `self.active` automatically on drop.
        let mut root_guard = RootGuard {
            active: Arc::clone(&self.active),
            root: canonical_root,
            lock_file: None,
        };
        let file = acquire_os_lock(
            &self.lock_dir,
            &self.lock_path(&root_guard.root),
            &root_guard.root,
            tool,
        )?;
        root_guard.lock_file = Some(file);
        Ok(root_guard)
    }

    /// Returns `true` when `canonical_root` currently has an active mutating lock in this process.
    pub fn is_locked(&self, canonical_root: &Path) -> bool {
        let guard = self.active.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.contains(canonical_root)
    }
}

impl Drop for RootGuard {
    fn drop(&mut self) {
        // Release the OS file lock before clearing the in-process set so another thread in this
        // process never observes the root as free while the OS lock is still held. Do not unlink
        // the lock file: unlinking races with concurrent openers on Unix.
        if let Some(file) = self.lock_file.take() {
            let _ = file.unlock();
            drop(file);
        }
        let mut guard = self.active.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&self.root);
    }
}

fn acquire_os_lock(
    lock_dir: &Path,
    lock_path: &Path,
    canonical_root: &Path,
    tool: &str,
) -> Result<File, ContractError> {
    fs::create_dir_all(lock_dir).map_err(|err| lock_error(tool, canonical_root, lock_path, &err))?;
    // Never truncate: opening with `truncate(true)` fails with a sharing violation on Windows
    // when another process already holds the lock.
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|err| lock_error(tool, canonical_root, lock_path, &err))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(busy_error(tool, canonical_root)),
        Err(TryLockError::Error(err)) => Err(lock_error(tool, canonical_root, lock_path, &err)),
    }
}

fn busy_error(tool: &str, canonical_root: &Path) -> ContractError {
    ContractError {
        code: "busy".to_string(),
        exit_code: 1,
        message: format!(
            "mutating tool '{tool}' refused: repository '{}' is busy with an active mutating operation (in this or another cutver-mcp process). cutver-mcp never queues mutations; retry after the current operation completes.",
            canonical_root.display()
        ),
    }
}

fn lock_error(tool: &str, canonical_root: &Path, lock_path: &Path, err: &std::io::Error) -> ContractError {
    ContractError {
        code: "lock_error".to_string(),
        exit_code: 1,
        message: format!(
            "mutating tool '{tool}' refused: could not acquire OS lock '{}' for repository '{}': {err}",
            lock_path.display(),
            canonical_root.display()
        ),
    }
}

/// Deterministic 128-bit FNV-1a hex digest mapping a canonical repository path to a flat lock
/// filename without extra dependencies (same parameters as `auth::digest_plan`).
fn digest_root(canonical_root: &Path) -> String {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    for &b in canonical_root.as_os_str().as_encoded_bytes() {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:032x}")
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let id = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("cutver-mcp-locks-unit-{label}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn same_root_returns_busy_immediately_and_releases_on_drop() {
        let lock_dir = TempDir::new("same-root");
        let locks = RootLocks::with_lock_dir(lock_dir.path.clone());
        let root_a = PathBuf::from("/repo-a");
        let root_b = PathBuf::from("/repo-b");

        let guard_a = locks.try_acquire(root_a.clone(), "release_bump").expect("first lock");
        assert!(locks.is_locked(&root_a));

        // Second mutation on same root fails immediately with `busy`.
        let err = locks
            .try_acquire(root_a.clone(), "gate_add")
            .expect_err("same root must refuse with busy");
        assert_eq!(err.code, "busy");
        assert_eq!(err.exit_code, 1);

        // Distinct root succeeds concurrently.
        let guard_b = locks
            .try_acquire(root_b.clone(), "release_bump")
            .expect("distinct root lock");
        assert!(locks.is_locked(&root_b));

        drop(guard_a);
        assert!(!locks.is_locked(&root_a));
        assert!(locks.is_locked(&root_b));

        // Re-acquiring root_a succeeds once guard_a is dropped.
        let _guard_a2 = locks
            .try_acquire(root_a.clone(), "release_publish")
            .expect("re-acquire after drop");
        drop(guard_b);
        assert!(!locks.is_locked(&root_b));
    }

    #[test]
    fn separate_lock_tables_sharing_lock_dir_enforce_os_lock_and_release_on_drop() {
        let lock_dir = TempDir::new("shared-dir");
        let locks_1 = RootLocks::with_lock_dir(lock_dir.path.clone());
        let locks_2 = RootLocks::with_lock_dir(lock_dir.path.clone());
        let root_a = PathBuf::from("/repo-a");
        let root_b = PathBuf::from("/repo-b");

        let guard_a = locks_1.try_acquire(root_a.clone(), "release_bump").expect("first lock");

        // Second independent lock table sees the OS file lock and returns `busy` immediately.
        let err = locks_2
            .try_acquire(root_a.clone(), "gate_add")
            .expect_err("second lock table must refuse with busy");
        assert_eq!(err.code, "busy");
        assert_eq!(err.exit_code, 1);
        assert!(!locks_2.is_locked(&root_a));

        // Distinct root on the second table succeeds concurrently.
        let _guard_b = locks_2
            .try_acquire(root_b, "gate_add")
            .expect("distinct root must succeed");

        drop(guard_a);
        let _guard_a2 = locks_2
            .try_acquire(root_a, "release_publish")
            .expect("second lock table must acquire after drop");
    }

    #[test]
    fn unusable_lock_dir_fails_closed_with_lock_error_without_leaking_in_memory_entry() {
        let parent = TempDir::new("bad-dir");
        let file_as_dir = parent.path.join("not-a-dir");
        fs::write(&file_as_dir, "blocker").expect("create file");

        let locks = RootLocks::with_lock_dir(file_as_dir);
        let root = PathBuf::from("/repo-fail-closed");

        let err = locks
            .try_acquire(root.clone(), "gate_add")
            .expect_err("unusable lock_dir must fail closed");
        assert_eq!(err.code, "lock_error");
        assert_eq!(err.exit_code, 1);
        assert!(!locks.is_locked(&root), "in-memory slot must roll back on lock_error");
    }

    #[test]
    fn lock_does_not_create_files_inside_repository_root() {
        let lock_dir = TempDir::new("outside-repo-locks");
        let repo = TempDir::new("outside-repo");
        let locks = RootLocks::with_lock_dir(lock_dir.path.clone());

        let guard = locks
            .try_acquire(repo.path.clone(), "config_init")
            .expect("acquire lock");
        let entries_while_locked = fs::read_dir(&repo.path).expect("read_dir").count();
        assert_eq!(entries_while_locked, 0, "repo must stay empty while locked");

        drop(guard);
        let entries_after_drop = fs::read_dir(&repo.path).expect("read_dir").count();
        assert_eq!(entries_after_drop, 0, "repo must stay empty after drop");
    }
}
