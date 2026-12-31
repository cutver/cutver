//! The Cutver release engine: everything the CLI drives, with no argument parser.
//!
//! `cutver` re-exports these modules at its own root, so `cutver::bump` and `cutver_core::bump` are
//! the same code. The split exists so a consumer that is not the CLI — an MCP server, a distribution
//! sink, a sibling binary — can cut a release without compiling `clap` or the command tree.
//!
//! Published on its own schedule (see `docs/adr/0007-publish-the-engine-as-cutver-core.md`): the
//! binary's version says nothing about this crate's API, so this version moves by hand.
//!
//! Because it moves by hand, this crate's surface is pinned. `api-signatures.txt` records every public
//! declaration as it was declared, and `tests/api_signatures.rs` fails when the surface and the version
//! disagree: a changed signature at an unmoved version is a red, and the snapshot refuses to refresh
//! until the version moves first. Before changing anything a consumer imports, read
//! `docs/internals/engine-api-snapshot.md`.

pub mod atomic;
pub mod attest;
pub mod bump;
pub mod changelog;
pub mod config;
pub mod contract;
pub mod conventional;
pub mod engine;
pub mod git;
pub mod init;
pub mod manifest;
pub mod plugin;
pub mod policy;
pub mod ports;
pub mod preflight;
pub mod proc;
pub mod semver_bump;
pub mod warnings;
pub mod workspace;
