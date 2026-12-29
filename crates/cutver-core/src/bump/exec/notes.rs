//! Release-notes drift: the file each tag must have, and the breaking commits each file must name.
//!
//! Both rules are blocking by decision (`odd/tasks/release-notes-gates.md` L2). Breaking-ness is read
//! from [`crate::conventional`], the same classifier the bump gate obeys, so the check and the release
//! cannot disagree about what a breaking change is.

use std::fs;
use std::path::Path;

use crate::config::Config;
use crate::conventional::ConventionalCommit;
use crate::git;
use semver::Version;

use crate::bump::Error;

/// What the notes gate found, expressed as data so `doctor --json` can carry it unchanged.
#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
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
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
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
    let in_scope = tags_by_version(config, &prefix)?;

    let mut drift = NotesDrift::default();
    for (index, (version, tag)) in in_scope.iter().enumerate() {
        // The floor decides which tags are checked, never what a range contains: a tag's range starts
        // at the tag immediately before it in the full list, whether or not that one is in scope.
        // Dropping it would attribute every older breaking commit to the first tag above the floor.
        if floor.as_ref().is_some_and(|floor| version < floor) {
            continue;
        }
        let path = config.root_dir.join(config.release_notes.path_for(tag));
        let Some(notes) = read_notes(&path) else {
            drift.missing_files.push(tag.clone());
            continue;
        };

        let previous = index.checked_sub(1).map(|i| in_scope[i].1.as_str());
        drift
            .unreferenced_breaking
            .extend(unnamed_breaking(config, tag, previous, tag, &notes)?);
    }

    Ok(drift)
}

/// The same two rules applied to the tag a bump is about to cut, which no tag list can contain yet
/// (`odd/tasks/release-notes-gates.md` S9).
///
/// The range ends at `HEAD`, because that is the commit the release commit will be built on, and it
/// starts at the highest existing tag below the pending version — the same "previous tag" the released
/// tags use. A pending version below the floor is out of scope like any other, and a tag this function
/// cannot read as a version is left alone: naming it is the tag guard's job, not this check's.
pub fn pending_notes(config: &Config, tag: &str) -> Result<NotesDrift, Error> {
    let prefix = git::TagPrefix::new(&config.git.tag_prefix);
    let floor = floor_version(config, &prefix);
    let Some(version) = tag_version(tag, &prefix) else {
        return Ok(NotesDrift::default());
    };
    if floor.as_ref().is_some_and(|floor| &version < floor) {
        return Ok(NotesDrift::default());
    }

    let mut drift = NotesDrift::default();
    let path = config.root_dir.join(config.release_notes.path_for(tag));
    let Some(notes) = read_notes(&path) else {
        drift.missing_files.push(tag.to_string());
        return Ok(drift);
    };

    let existing = tags_by_version(config, &prefix)?;
    let previous = existing
        .iter()
        .rev()
        .find(|(existing, _)| existing < &version)
        .map(|(_, name)| name.as_str());
    drift.unreferenced_breaking = unnamed_breaking(config, tag, previous, "HEAD", &notes)?;
    Ok(drift)
}

/// The gate `cutver bump` applies to itself: the drift of the tag it is about to cut, as a refusal.
///
/// Cheap and read-only, so the pipeline can call it before the preflight suite and the hooks, and on a
/// dry run too (S11). Nothing here writes, tags or stages anything.
///
/// The refusal is one `bump::Error::NotesGate(String)`: the rules and their wording belong to this module,
/// and `crates/cutver-core/src/bump/types.rs` sits at its 400-line ceiling (`tests/source_line_budget.rs`), so it cannot carry
/// a variant per rule.
pub(crate) fn check_pending(config: &Config, tag: &str) -> Result<(), Error> {
    if !config.release_notes.declared {
        return Ok(());
    }
    let drift = pending_notes(config, tag)?;
    let path = config.release_notes.path_for(tag);
    if !drift.missing_files.is_empty() {
        return Err(Error::NotesGate(format!(
            "the release notes for '{tag}' are missing or blank at '{path}'\n  Where: the release-notes gate, before the `[preflight]` commands, the hooks and any manifest write\n  Fix: write the notes this release will publish, commit them, and re-run. Declaring `[release_notes]` in cutver.toml is what makes them a precondition, and the release body comes from that file: without it the run would render the template instead. Nothing was written, staged, committed or tagged."
        )));
    }
    if !drift.unreferenced_breaking.is_empty() {
        let total = drift.unreferenced_breaking.len();
        let hashes = drift
            .unreferenced_breaking
            .iter()
            .map(|entry| entry.short_hash.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::NotesGate(format!(
            "the release notes for '{tag}' do not name {total} breaking commit(s) of its range: {hashes}\n  Where: the release-notes gate, before the `[preflight]` commands, the hooks and any manifest write\n  Fix: name each one in '{path}' by its pull request (`#<number>`) or by its 7-character short hash, commit the change, and re-run. A breaking change nobody reads in the notes is the gap this gate exists for. Nothing was written, staged, committed or tagged."
        )));
    }
    Ok(())
}

/// Reads the non-blank declared `[release_notes]` file for `tag`, or `Ok(None)` when undeclared or absent.
pub(crate) fn read_declared_notes(config: &Config, tag: &str) -> Result<Option<String>, Error> {
    if !config.release_notes.declared {
        return Ok(None);
    }
    let path = config.root_dir.join(config.release_notes.path_for(tag));
    Ok(read_notes(&path))
}

/// Validates a tag's notes text against breaking commits in its range when `[release_notes]` is declared.
pub(crate) fn validate_tag_notes(config: &Config, tag: &str, notes: &str, source_label: &str) -> Result<(), Error> {
    if !config.release_notes.declared {
        return Ok(());
    }
    if notes.trim().is_empty() {
        return Err(Error::NotesGate(format!(
            "the release notes for '{tag}' are blank at '{source_label}'\n  Where: `cutver release notes-sync`, before dispatching any `forge.v1` plugin\n  Fix: write non-empty release notes and re-run. Nothing was synced."
        )));
    }
    let prefix = git::TagPrefix::new(&config.git.tag_prefix);
    let floor = floor_version(config, &prefix);
    let Some(version) = tag_version(tag, &prefix) else {
        return Ok(());
    };
    if floor.as_ref().is_some_and(|floor| &version < floor) {
        return Ok(());
    }
    let existing = tags_by_version(config, &prefix)?;
    let previous = existing
        .iter()
        .rev()
        .find(|(existing, _)| existing < &version)
        .map(|(_, name)| name.as_str());
    let unnamed = unnamed_breaking(config, tag, previous, tag, notes)?;
    if !unnamed.is_empty() {
        let hashes = unnamed
            .iter()
            .map(|entry| entry.short_hash.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::NotesGate(format!(
            "the release notes for '{tag}' do not name {} breaking commit(s) of its range: {hashes}\n  Where: `cutver release notes-sync`, before dispatching any `forge.v1` plugin\n  Fix: name each one in '{source_label}' by its pull request (`#<number>`) or 7-character short hash and re-run. Nothing was synced.",
            unnamed.len()
        )));
    }
    Ok(())
}

/// The existing tags a notes rule can apply to, oldest first.
fn tags_by_version(config: &Config, prefix: &git::TagPrefix) -> Result<Vec<(Version, String)>, Error> {
    let mut in_scope: Vec<(Version, String)> = Vec::new();
    for tag in git::list_tags(&config.root_dir, Some(&config.git.tag_prefix))? {
        let Ok(name) = git::TagName::parse(&tag) else {
            continue;
        };
        if name.is_floating_major(prefix) {
            continue;
        }
        let Ok(version) = Version::parse(name.normalize_version(prefix)) else {
            continue;
        };
        in_scope.push((version, tag));
    }
    in_scope.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(in_scope)
}

/// The version a tag name carries, or `None` when it does not name one.
fn tag_version(tag: &str, prefix: &git::TagPrefix) -> Option<Version> {
    let name = git::TagName::parse(tag).ok()?;
    Version::parse(name.normalize_version(prefix)).ok()
}

/// The notes text, or `None` when the file is absent, unreadable or blank.
fn read_notes(path: &Path) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(text) if !text.trim().is_empty() => Some(text),
        _ => None,
    }
}

/// Breaking commits of `previous..end` that `notes` never name.
fn unnamed_breaking(
    config: &Config,
    tag: &str,
    previous: Option<&str>,
    end: &str,
    notes: &str,
) -> Result<Vec<UnreferencedBreaking>, Error> {
    let mut unnamed = Vec::new();
    for commit in git::raw_commits_between(&config.root_dir, previous, end)? {
        let breaking = ConventionalCommit::parse(&commit.message)
            .is_some_and(|parsed| parsed.is_breaking && ships_a_change(&parsed.commit_type));
        if !breaking || names_commit(notes, &commit) {
            continue;
        }
        unnamed.push(UnreferencedBreaking {
            tag: tag.to_string(),
            short_hash: commit.short_hash.clone(),
        });
    }
    Ok(unnamed)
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
