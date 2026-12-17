//! Per-repository non-blocking lock table for mutating MCP operations (`#324` T6, S6, Pillar I.3).
//!
//! Every mutating tool canonicalizes its explicit `root` once and attempts a non-blocking lock
//! acquisition before planning, elicitation, or execution:
//! - A second mutating call targeting the same canonical repository root immediately receives a
//!   typed `busy` refusal instead of queueing behind an active release.
//! - Calls targeting distinct canonical roots acquire independent entries and proceed in parallel.
//! - Read-only tools never acquire this lock and are never blocked by active mutations.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::runner::ContractError;

/// Thread-safe set of canonical repository roots currently executing a mutating tool.
#[derive(Debug, Clone, Default)]
pub struct RootLocks {
    active: Arc<Mutex<HashSet<PathBuf>>>,
}

/// RAII guard holding one canonical repository root lock until dropped.
#[derive(Debug)]
pub struct RootGuard {
    active: Arc<Mutex<HashSet<PathBuf>>>,
    root: PathBuf,
}

impl RootLocks {
    /// Attempts a non-blocking lock on `canonical_root`. Returns a typed `busy` refusal when
    /// another mutating operation is already active on the same canonical repository.
    pub fn try_acquire(&self, canonical_root: PathBuf, tool: &str) -> Result<RootGuard, ContractError> {
        let mut guard = self.active.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !guard.insert(canonical_root.clone()) {
            return Err(ContractError {
                code: "busy".to_string(),
                exit_code: 1,
                message: format!(
                    "mutating tool '{tool}' refused: repository '{}' is busy with an active mutating operation. cutver-mcp never queues mutations; retry after the current operation completes.",
                    canonical_root.display()
                ),
            });
        }
        Ok(RootGuard {
            active: Arc::clone(&self.active),
            root: canonical_root,
        })
    }

    /// Returns `true` when `canonical_root` currently has an active mutating lock.
    pub fn is_locked(&self, canonical_root: &Path) -> bool {
        let guard = self.active.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.contains(canonical_root)
    }
}

impl Drop for RootGuard {
    fn drop(&mut self) {
        let mut guard = self.active.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&self.root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_root_returns_busy_immediately_and_releases_on_drop() {
        let locks = RootLocks::default();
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
}
