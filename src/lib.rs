//! Cutver: the release engine and the CLI that drives it.
//!
//! The engine moved to `crates/cutver-core` so a consumer that is not the CLI can use it without
//! compiling `clap`. Every module is re-exported here, under the path it had before the move, so
//! `cutver::bump::plan` keeps resolving and no published path disappears. The re-export is the whole
//! content of this file on purpose: anything that grows here belongs in the engine or in `cli`.

pub use cutver_core::atomic;
pub use cutver_core::bump;
pub use cutver_core::changelog;
pub use cutver_core::config;
pub use cutver_core::contract;
pub use cutver_core::conventional;
pub use cutver_core::git;
pub use cutver_core::init;
pub use cutver_core::manifest;
pub use cutver_core::plugin;
pub use cutver_core::policy;
pub use cutver_core::preflight;
pub use cutver_core::proc;
pub use cutver_core::semver_bump;
pub use cutver_core::warnings;

pub mod cli;
