//! Reference, branch, tag, and remote URL queries backed by `gix`.

use std::collections::HashSet;
use std::io;
use std::path::Path;

use gix::ObjectId;
use gix::bstr::ByteSlice;

use super::super::ops::is_floating_major_tag;
use super::super::port::{GitCliAdapter, GitReader};
use super::super::remote::normalize_repo_url;
use super::super::types::Error;

pub(super) fn rev_parse(repo: &gix::Repository, rev: &str) -> Result<String, Error> {
    let id = repo.rev_parse_single(rev).map_err(|err| Error::Output {
        source: io::Error::other(format!("gix rev-parse '{rev}': {err}")),
    })?;
    Ok(id.detach().to_string())
}

pub(super) fn current_branch(repo: &gix::Repository) -> Result<String, Error> {
    let head = repo.head().map_err(|err| Error::Output {
        source: io::Error::other(format!("gix head: {err}")),
    })?;
    let Some(name) = head.referent_name() else {
        return Err(Error::Guard {
            detail: "HEAD is detached".to_string(),
        });
    };
    Ok(name.shorten().to_string())
}

pub(super) fn remote_url(repo: &gix::Repository) -> Option<String> {
    let config = repo.config_snapshot();
    let raw = config.string("remote.origin.url")?;
    let text = raw.to_str().ok()?.trim();
    if text.is_empty() {
        return None;
    }
    Some(normalize_repo_url(text))
}

pub(super) fn has_remote(repo: &gix::Repository, remote_name: &str) -> bool {
    repo.remote_names()
        .iter()
        .any(|name| name.as_bstr() == remote_name.as_bytes().as_bstr())
}

pub(super) fn tag_exists(repo: &gix::Repository, tag_name: &str) -> Result<bool, Error> {
    let full = format!("refs/tags/{tag_name}");
    Ok(repo.try_find_reference(&full).map_err(ref_err)?.is_some())
}

pub(super) fn list_tags(repo: &gix::Repository, tag_prefix: Option<&str>) -> Result<Vec<String>, Error> {
    let platform = repo.references().map_err(ref_err)?;
    let iter = platform.prefixed("refs/tags/").map_err(ref_err)?;
    let prefix = tag_prefix.filter(|p| !p.is_empty());
    let mut tags = Vec::new();
    for reference in iter {
        let reference = reference.map_err(|err| Error::Output {
            source: io::Error::other(format!("gix tag iter: {err}")),
        })?;
        let name = reference.name().shorten().to_string();
        if prefix.is_some_and(|p| !name.starts_with(p)) {
            continue;
        }
        tags.push(name);
    }
    tags.sort();
    Ok(tags)
}

pub(super) fn latest_tag(
    repo: &gix::Repository,
    repo_path: &Path,
    tag_prefix: Option<&str>,
) -> Result<Option<String>, Error> {
    let Ok(head_id) = repo.head_id() else {
        return Ok(None);
    };
    let head = head_id.detach();
    let tag_map = peeled_tags(repo, tag_prefix)?;
    if tag_map.is_empty() {
        return Ok(None);
    }
    let Some((tag_name, target_id)) = nearest_tag(repo, head, &tag_map)? else {
        return Ok(None);
    };
    if !is_floating_major_tag(&tag_name, tag_prefix) {
        return Ok(Some(tag_name));
    }
    if let Some(sibling) = non_floating_at_commit(&tag_map, target_id, tag_prefix) {
        return Ok(Some(sibling));
    }
    GitCliAdapter.latest_tag(repo_path, tag_prefix)
}

fn peeled_tags(repo: &gix::Repository, tag_prefix: Option<&str>) -> Result<Vec<(String, ObjectId)>, Error> {
    let platform = repo.references().map_err(ref_err)?;
    let iter = platform.prefixed("refs/tags/").map_err(ref_err)?;
    let prefix = tag_prefix.filter(|p| !p.is_empty());
    let mut out = Vec::new();
    for reference in iter {
        let mut reference = reference.map_err(|err| Error::Output {
            source: io::Error::other(format!("gix tag iter: {err}")),
        })?;
        let name = reference.name().shorten().to_string();
        if prefix.is_some_and(|p| !name.starts_with(p)) {
            continue;
        }
        if let Ok(id) = reference.peel_to_id() {
            out.push((name, id.detach()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn nearest_tag(
    repo: &gix::Repository,
    head: ObjectId,
    tags: &[(String, ObjectId)],
) -> Result<Option<(String, ObjectId)>, Error> {
    let by_target: std::collections::HashMap<ObjectId, &str> = tags
        .iter()
        .filter(|(name, _)| !is_floating_major_tag(name, None))
        .map(|(name, id)| (*id, name.as_str()))
        .collect();
    let all_targets: std::collections::HashMap<ObjectId, &str> =
        tags.iter().map(|(name, id)| (*id, name.as_str())).collect();

    let mut seen = HashSet::new();
    let walk = repo.rev_walk([head]).all().map_err(ref_err)?;
    for item in walk {
        let info = item.map_err(ref_err)?;
        let oid = info.id;
        if !seen.insert(oid) {
            continue;
        }
        if let Some(name) = by_target.get(&oid) {
            return Ok(Some(((*name).to_string(), oid)));
        }
        if let Some(name) = all_targets.get(&oid) {
            return Ok(Some(((*name).to_string(), oid)));
        }
    }
    Ok(None)
}

fn non_floating_at_commit(tags: &[(String, ObjectId)], target: ObjectId, prefix: Option<&str>) -> Option<String> {
    tags.iter()
        .find(|(name, oid)| *oid == target && !is_floating_major_tag(name, prefix))
        .map(|(name, _)| name.clone())
}

fn ref_err(err: impl std::fmt::Display) -> Error {
    Error::Output {
        source: io::Error::other(format!("gix ref error: {err}")),
    }
}
