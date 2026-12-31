//! What the closing phase reads before it writes: the interpolation context `[publish].commands`
//! render against, the notes this invocation carries, and the version the previous tag names. Out of
//! the facade to stay under the source ceiling; behaviour is unchanged.

use std::io::{self, Read};

use semver::Version;

use crate::bump::Error;
use crate::bump::exec::command::read;
use crate::bump::exec::guard;
use crate::bump::types::BumpLevel;
use crate::changelog;
use crate::config::Config;
use crate::git;
use crate::semver_bump::{self, Channel};

use super::{NOTES_STDIN, PublishRequest, notes_are_streamed};

pub(super) fn publish_context(
    config: &Config,
    request: &PublishRequest,
    version: &Version,
) -> Result<(changelog::InterpolationContext, Option<String>), Error> {
    let repo = &config.root_dir;
    let tag_prefix = match request.package.as_deref() {
        Some(name) => crate::bump::exec::package::tag_prefix_for(
            name,
            &config.git.tag_prefix,
            config.workspace.tag_template.as_deref(),
        ),
        None => config.git.tag_prefix.as_str().to_string(),
    };
    let prev_tag = git::latest_tag(repo, Some(&tag_prefix))?;
    // The closing phase runs after the bump, so the previous version is only readable from the tag.
    let previous = previous_version(prev_tag.as_deref(), &tag_prefix, version);
    let context = guard::build_context(
        repo,
        &previous,
        version,
        &request.tag,
        prev_tag.as_deref(),
        BumpLevel::Auto,
        false,
        &request.release_date,
    );
    let notes = read_notes(config, request)?;
    Ok((context, notes))
}

/// The release notes this invocation carries: the declared `--notes-file`, stdin when `-`, or
/// `[release_notes] path_for(tag)` when declared in `cutver.toml` (ADR-0014).
///
/// A stream that carries nothing is an error rather than `Some("")`: the closing phase publishes a
/// release nobody can correct afterwards, so empty notes are a refusal, not a default (#306).
fn read_notes(config: &Config, request: &PublishRequest) -> Result<Option<String>, Error> {
    match request.notes_file.as_deref() {
        None => crate::bump::exec::notes::read_declared_notes(config, &request.tag),
        Some(_) if notes_are_streamed(request) => {
            let mut notes = String::new();
            io::stdin().read_to_string(&mut notes).map_err(|source| Error::Read {
                path: NOTES_STDIN.to_string(),
                source,
            })?;
            if notes.trim().is_empty() {
                return Err(Error::EmptyNotesStream);
            }
            Ok(Some(notes))
        }
        Some(path) => Ok(Some(read(path)?)),
    }
}

/// The version the previous tag names, so the closing phase renders `previous_version` the way the
/// inline phase does. A tag that does not carry `tag_prefix` or a semver after it names no version.
fn previous_version(prev_tag: Option<&str>, tag_prefix: &str, version: &Version) -> Version {
    prev_tag
        .and_then(|tag| tag.strip_prefix(tag_prefix))
        .and_then(|rest| Version::parse(rest).ok())
        .unwrap_or_else(|| version.clone())
}

/// What the closing phase does about the floating major tag: the tag it moves, or the line saying why
/// it deliberately moves none (#326 T6). The plan carries the same shape, so both trees speak alike.
pub(super) struct Floating {
    pub tag: Option<String>,
    pub skipped: Option<String>,
}

/// The floating major tag rule, on the closing side (#326 T6, ADR-0005): **stable-only**. The plan
/// decides what it reports; `cutver publish` reads no plan, so it answers from the version it publishes,
/// and a prerelease publishes exactly its own version.
pub(super) fn floating_tag(config: &Config, version: &Version) -> Floating {
    let named = git::tag_name(&config.git.tag_prefix, &version.major.to_string());
    if !config.git.floating_major_tag {
        return Floating {
            tag: None,
            skipped: None,
        };
    }
    if semver_bump::channel_of(version) == Channel::Stable.as_str() {
        return Floating {
            tag: Some(named),
            skipped: None,
        };
    }
    Floating {
        tag: None,
        skipped: Some(format!(
            "the floating major tag '{named}' is not moved: {version} is a prerelease, and that tag is stable-only (ADR-0005)"
        )),
    }
}
