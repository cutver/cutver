//! Release-notes drift: the file each tag must have, and the breaking commits each file must name.
//!
//! Both rules are blocking by decision (`odd/tasks/release-notes-gates.md` L2). Breaking-ness is read
//! from [`crate::conventional`], the same classifier the bump gate obeys, so the check and the release
//! cannot disagree about what a breaking change is.

use std::fs;

use crate::config::Config;
use crate::conventional::ConventionalCommit;
use crate::git;
use semver::Version;

use crate::bump::Error;

/// What the notes gate found, expressed as data so `doctor --json` can carry it unchanged.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct NotesDrift {
    /// Tags at or above the floor whose notes file is absent, unreadable or blank.
    pub missing_files: Vec<String>,
    /// Breaking commits of a tag's range that the tag's notes never name.
    pub unreferenced_breaking: Vec<UnreferencedBreaking>,
}

impl NotesDrift {
    /// True when neither rule found anything.
    pub fn is_empty(&self) -> bool {
        self.missing_files.is_empty() && self.unreferenced_breaking.is_empty()
    }
}

/// One breaking commit a notes file fails to name.
#[derive(Debug, PartialEq, Eq)]
pub struct UnreferencedBreaking {
    pub tag: String,
    pub short_hash: String,
}

/// Checks the two notes rules for every tag the configuration puts in scope.
///
/// A tag is in scope when it is not a floating major tag and its version is at or above
/// `[release_notes] since`. Tags whose version cannot be parsed are skipped: they are not releases.
pub fn doctor_notes(config: &Config) -> Result<NotesDrift, Error> {
    let prefix = git::TagPrefix::new(&config.git.tag_prefix);
    let floor = floor_version(config, &prefix);

    let mut in_scope: Vec<(Version, String)> = Vec::new();
    for tag in git::list_tags(&config.root_dir, Some(&config.git.tag_prefix))? {
        let Ok(name) = git::TagName::parse(&tag) else {
            continue;
        };
        if name.is_floating_major(&prefix) {
            continue;
        }
        let Ok(version) = Version::parse(name.normalize_version(&prefix)) else {
            continue;
        };
        in_scope.push((version, tag));
    }
    in_scope.sort_by(|a, b| a.0.cmp(&b.0));

    let mut drift = NotesDrift::default();
    for (index, (version, tag)) in in_scope.iter().enumerate() {
        // The floor decides which tags are checked, never what a range contains: a tag's range starts
        // at the tag immediately before it in the full list, whether or not that one is in scope.
        // Dropping it would attribute every older breaking commit to the first tag above the floor.
        if floor.as_ref().is_some_and(|floor| version < floor) {
            continue;
        }
        let path = config.root_dir.join(config.release_notes.path_for(tag));
        let notes = match fs::read_to_string(&path) {
            Ok(text) if !text.trim().is_empty() => text,
            _ => {
                drift.missing_files.push(tag.clone());
                continue;
            }
        };

        let previous = index.checked_sub(1).map(|i| in_scope[i].1.as_str());
        for commit in git::raw_commits_between(&config.root_dir, previous, tag)? {
            let breaking = ConventionalCommit::parse(&commit.message)
                .is_some_and(|parsed| parsed.is_breaking && ships_a_change(&parsed.commit_type));
            if !breaking || names_commit(&notes, &commit) {
                continue;
            }
            drift.unreferenced_breaking.push(UnreferencedBreaking {
                tag: tag.clone(),
                short_hash: commit.short_hash.clone(),
            });
        }
    }

    Ok(drift)
}

/// Commit types that cannot break a consumer on their own: documentation, tests, CI and housekeeping.
///
/// A commit of one of these that carries `BREAKING CHANGE:` is describing the rule, not applying it. The
/// case that names the rule: the commit that writes a release's notes quotes the token in the prose it
/// documents, and asking it to name itself in the notes it just wrote is a loop nobody can close. The
/// classifier still decides what breaking means, and the bump gate still reads it alone; this decides
/// only whether a commit that shipped to a reader can be the break.
const NON_SHIPPING_TYPES: [&str; 6] = ["docs", "test", "tests", "ci", "style", "chore"];

/// True when a commit of this type can reach a consumer.
fn ships_a_change(commit_type: &str) -> bool {
    !NON_SHIPPING_TYPES.contains(&commit_type.to_ascii_lowercase().as_str())
}

/// The `since` floor as a comparable version, or `None` when it is absent or unparseable.
fn floor_version(config: &Config, prefix: &git::TagPrefix) -> Option<Version> {
    let raw = config.release_notes.since.as_deref()?;
    let name = git::TagName::parse(raw).ok()?;
    Version::parse(name.normalize_version(prefix)).ok()
}

/// True when the notes name this commit by its short hash or by the pull request its subject carries.
fn names_commit(notes: &str, commit: &git::RawCommit) -> bool {
    if notes.contains(&commit.short_hash) {
        return true;
    }
    pull_request(&commit.message).is_some_and(|number| names_pull_request(notes, number))
}

/// The pull request number a commit message carries, from its subject's `(#123)` trailer.
fn pull_request(message: &str) -> Option<u32> {
    let subject = message.lines().next().unwrap_or_default();
    let mut rest = subject;
    while let Some(at) = rest.find('#') {
        let after = &rest[at + 1..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(number) = digits.parse::<u32>() {
            return Some(number);
        }
        rest = after;
    }
    None
}

/// True when the notes carry `#<number>` as a whole number, so `#70` is not a reference to `#7`.
fn names_pull_request(notes: &str, number: u32) -> bool {
    let needle = format!("#{number}");
    notes.match_indices(&needle).any(|(at, _)| {
        let next = notes[at + needle.len()..].chars().next();
        !next.is_some_and(|c| c.is_ascii_digit())
    })
}
