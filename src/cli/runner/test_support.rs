//! Helpers the CLI layer's tests share.
//!
//! They live in their own module because several files that use them sit at the repository's line
//! ceiling (`CONTRACT.md:174`), so a copy in each of them is one copy too many.

use crate::warnings::WarningSink;

/// A sink that renders nothing: a test that uses it asserts an exit code or an output, not the
/// warning channel, and an empty renderer keeps its stderr clean.
pub(crate) fn quiet() -> WarningSink {
    WarningSink::new(|_: &str| {})
}
