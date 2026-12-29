//! Post-release notes synchronization through a `forge.v1` plugin (ADR-0014).
//!
//! Updating published release notes never rewrites Git history, never moves tags, and never touches
//! `post-release` attestations. Resolution order is explicit `--notes-file` (or `-` for stdin), then
//! `[release_notes] path_for(tag)` when declared, else fail closed.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::bump::Error;
use crate::bump::exec::command::read;
use crate::bump::exec::notes;
use crate::config::Config;
use crate::git;
use crate::plugin::PluginManager;
use crate::plugin::dto::ForgeSyncNotesRequest;
use crate::plugin::types::PluginName;

/// Inputs for [`run_notes_sync`].
#[derive(Debug, Clone)]
pub struct NotesSyncRequest {
    pub tag: String,
    pub notes_file: Option<PathBuf>,
    pub plugin: Option<String>,
    pub dry_run: bool,
}

/// Structured result reported by `cutver release notes-sync` and its `--json` channel.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NotesSyncSummary {
    pub tag: String,
    pub version: String,
    pub commit: String,
    pub source: String,
    pub plugin: String,
    pub release_id: Option<String>,
    pub release_url: Option<String>,
    pub changed: bool,
    pub dry_run: bool,
}

/// Validates notes and dispatches `forge.v1` `sync_notes` for an existing local tag.
pub fn run_notes_sync(config: &Config, request: &NotesSyncRequest) -> Result<NotesSyncSummary, Error> {
    let repo = &config.root_dir;
    let commit = git::rev_parse(repo, &format!("{}^{{commit}}", request.tag)).map_err(|_| {
        Error::NotesGate(format!(
            "tag '{}' does not exist in this repository\n  Where: `cutver release notes-sync`, before reading notes or calling any plugin\n  Fix: pass an existing release tag (for example `--tag v1.0.0`) or fetch tags first (`git fetch --tags`). Nothing was synced.",
            request.tag
        ))
    })?;
    let version = derive_version(&request.tag, &config.git.tag_prefix);
    let (source, body) = resolve_notes(config, request)?;
    notes::validate_tag_notes(config, &request.tag, &body, &source)?;

    let manager = PluginManager::from_config(&config.plugins, repo)?;
    let plugin_name = match request.plugin.as_deref() {
        Some(raw) => PluginName::new(raw).map_err(|e| Error::NotesGate(e.to_string()))?,
        None => manager.resolve_forge_plugin()?.clone(),
    };

    let response = manager.dispatch_forge_sync_notes(
        &plugin_name,
        &ForgeSyncNotesRequest {
            root_dir: repo.to_string_lossy().replace('\\', "/"),
            version: version.clone(),
            tag_name: request.tag.clone(),
            commit_sha: commit.clone(),
            notes: body,
            dry_run: request.dry_run,
            source: Some(source.clone()),
        },
    )?;

    crate::bump::exec::hooks::run_post_notes_sync(
        config,
        &manager,
        &version,
        &request.tag,
        &commit,
        &source,
        plugin_name.as_str(),
        response.changed,
        request.dry_run,
    )?;

    Ok(NotesSyncSummary {
        tag: request.tag.clone(),
        version,
        commit,
        source,
        plugin: plugin_name.to_string(),
        release_id: response.release_id,
        release_url: response.release_url,
        changed: response.changed,
        dry_run: response.dry_run,
    })
}

fn resolve_notes(config: &Config, request: &NotesSyncRequest) -> Result<(String, String), Error> {
    if let Some(path) = request.notes_file.as_deref() {
        if path == Path::new("-") {
            let mut body = String::new();
            io::stdin().read_to_string(&mut body).map_err(|source| Error::Read {
                path: "-".to_string(),
                source,
            })?;
            if body.trim().is_empty() {
                return Err(Error::EmptyNotesStream);
            }
            return Ok(("-".to_string(), body));
        }
        let target = if path.is_absolute() {
            path.to_path_buf()
        } else {
            config.root_dir.join(path)
        };
        let body = read(&target)?;
        let label = relativize(&target, &config.root_dir);
        if body.trim().is_empty() {
            return Err(Error::NotesGate(format!(
                "the release notes file '{label}' is blank\n  Where: `cutver release notes-sync`, before dispatching any `forge.v1` plugin\n  Fix: write non-empty release notes to '{label}' and re-run. Nothing was synced."
            )));
        }
        return Ok((label, body));
    }

    if !config.release_notes.declared {
        return Err(Error::NotesGate(
            "no release notes source was provided: neither `--notes-file` was passed nor `[release_notes]` is declared in cutver.toml\n  Where: `cutver release notes-sync`, before dispatching any `forge.v1` plugin\n  Fix: pass `--notes-file <PATH>` (or `-` for stdin), or declare `[release_notes]` in cutver.toml with `<dir>/<tag>.md`. Nothing was synced.".to_string(),
        ));
    }

    let rel = config.release_notes.path_for(&request.tag);
    let target = config.root_dir.join(&rel);
    if !target.is_file() {
        return Err(Error::NotesGate(format!(
            "the release notes for '{}' are missing at '{rel}'\n  Where: `cutver release notes-sync`, before dispatching any `forge.v1` plugin\n  Fix: create '{rel}' or pass `--notes-file <PATH>`. Nothing was synced.",
            request.tag
        )));
    }
    let body = read(&target)?;
    if body.trim().is_empty() {
        return Err(Error::NotesGate(format!(
            "the release notes for '{}' are blank at '{rel}'\n  Where: `cutver release notes-sync`, before dispatching any `forge.v1` plugin\n  Fix: write non-empty release notes to '{rel}' and re-run. Nothing was synced.",
            request.tag
        )));
    }
    Ok((rel, body))
}

fn derive_version(tag: &str, tag_prefix: &str) -> String {
    if let Some(rest) = tag.strip_prefix(tag_prefix)
        && semver::Version::parse(rest).is_ok()
    {
        return rest.to_string();
    }
    if let Some((_, rest)) = tag.rsplit_once("-v")
        && semver::Version::parse(rest).is_ok()
    {
        return rest.to_string();
    }
    if let Some(rest) = tag.strip_prefix('v')
        && semver::Version::parse(rest).is_ok()
    {
        return rest.to_string();
    }
    tag.to_string()
}

fn relativize(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
