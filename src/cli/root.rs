//! Where an invocation resolves the repository from (#346 block 3, #326 phase 6 gap 9).
//!
//! `cutver` used to answer only about the directory the process stood in: configuration discovery,
//! `--config`, `init`'s target and `open`'s fallback all asked `std::env::current_dir()`, so driving a
//! repository from a program meant reconciling two directory changes (the process's, and the child's).
//! `--root <PATH>` names that starting directory instead.
//!
//! The rule lives here once, and every caller keeps its own failure sentence: an unreadable working
//! directory still fails through the command that needed it, with the code and the text it always
//! printed. Resolving the root once, at dispatch, would collapse three command-specific messages into
//! one, and `--root` is an addition, not a renegotiation of how a missing directory is reported.

use std::io;
use std::path::{Path, PathBuf};

/// The directory this invocation starts resolving the repository from.
///
/// With `--root <PATH>` it is that path — resolved against the process working directory when it is
/// relative, the same rule a relative `--config` follows, so the flag composes with the way every other
/// flag spells a path — and without the flag it is the working directory itself, byte for byte what
/// every command used before the flag existed.
///
/// The value is a *starting* directory, not an assertion: discovery still walks up from it for
/// `cutver.toml` and still stops at `.git`, exactly as it walks up from the working directory
/// (`crates/cutver-core/src/config/discovery.rs`).
pub fn repository_start(root: Option<&Path>) -> io::Result<PathBuf> {
    match root {
        Some(given) if given.is_absolute() => Ok(given.to_path_buf()),
        Some(given) => Ok(std::env::current_dir()?.join(given)),
        None => std::env::current_dir(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absolute_root_is_the_start_directory_unchanged() {
        let given = if cfg!(windows) {
            Path::new(r"C:\work\repo")
        } else {
            Path::new("/work/repo")
        };

        let start = repository_start(Some(given)).expect("an absolute root needs no working directory");

        assert_eq!(start, given);
    }

    #[test]
    fn a_relative_root_resolves_against_the_working_directory() {
        let start = repository_start(Some(Path::new("nested/repo"))).expect("a working directory to join onto");

        assert!(
            start.is_absolute(),
            "the answer must be absolute, got {}",
            start.display()
        );
        assert!(
            start.ends_with(Path::new("nested/repo")),
            "the relative root must be joined onto the working directory, got {}",
            start.display()
        );
    }

    #[test]
    fn no_root_answers_the_working_directory() {
        let expected = std::env::current_dir().expect("this test needs a working directory");

        let start = repository_start(None).expect("the working directory to be readable");

        assert_eq!(start, expected);
    }
}
