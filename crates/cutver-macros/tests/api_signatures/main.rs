//! S1 of `odd/tasks/ecosystem-gates.md`: `cutver-macros`'s public surface is pinned in
//! `crates/cutver-macros/api-signatures.txt`, and touching that surface without moving the crate's
//! version is a red.
//!
//! Why it exists, in the numbers that named it: one cycle published `cutver-macros` **0.4.0 and 0.5.0
//! within an hour**, because each unit changed a signature the CLI consumes and the only detector in
//! the pipeline was `Publish dry-run`, the last gate. A pinned surface names the change in the commit
//! that makes it.
//!
//! The comparison is offline on purpose. `rustdoc --output-format json` — the only authoritative
//! answer to "what is this crate's public API" — answers `the -Z unstable-options flag must be passed`
//! on stable 1.100.1, and `cargo public-api` is a second toolchain to install. So the surface is
//! re-derived from `src/` with `syn`, which is already in `Cargo.lock` as a transitive dependency of
//! this crate's derives, and the snapshot file — not the registry — is the record of what was last
//! published.
//!
//! Reachability is deliberately **not** computed. Resolving `crate::`/`self::`/`super::`/glob
//! re-export paths is name resolution, and a hand-written second resolver inside a gate about trust
//! would be the defect it guards against. What that costs is stated where a reader meets it: a `pub`
//! item in a private module is pinned too, so changing one moves the version or — the better fix —
//! demotes it to `pub(crate)`. What it buys is the shape that made 0.4.0 and 0.5.0 possible:
//! `bump::exec::doctor` is a `pub` item inside a private module, re-exported by `pub use`, and a
//! `pub mod` walk would have missed it.
//!
//! Refresh after a deliberate, version-moved change:
//!
//! ```text
//! API_SNAPSHOT=update cargo test -p cutver-macros --test api_signatures
//! ```
//!
//! The refresh is refused while the crate version still equals the version the snapshot records,
//! which is the whole mechanism: the only way to write a changed surface into the file is to move
//! `[package] version` in the same commit.
//!
//! Scope, stated so nobody reads it as more than it is: this gate makes a surface change and a
//! version move inseparable. It does not decide *which* bump — a breaking change that moves 0.5.0 to
//! 0.5.1 passes it. That judgement stays a human's, and the snapshot diff is what they judge.

mod proofs;
mod surface;

use std::path::Path;

use surface::{UPDATE_ENV, UPDATE_VALUE, gate, refresh};

// ---------------------------------------------------------------------------------------------
// The gate over this repository
// ---------------------------------------------------------------------------------------------

/// The gate. `API_SNAPSHOT=update` is the writer, and it is the only writer.
#[test]
fn the_committed_snapshot_pins_the_crate_surface() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    if std::env::var(UPDATE_ENV).ok().as_deref() == Some(UPDATE_VALUE) {
        if let Err(problem) = refresh(root) {
            panic!("{problem}");
        }
        return;
    }
    if let Err(problem) = gate(root) {
        panic!("{problem}");
    }
}
