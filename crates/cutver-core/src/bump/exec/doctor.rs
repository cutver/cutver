use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;

use crate::bump::exec::command::read;
use crate::bump::exec::manifest::{current_source_with_content, read_effective_manifest};
use crate::bump::{ChangelogDrift, Drift, Error};
use crate::changelog;
use crate::config::{Config, VersioningMode};
use crate::git;
use crate::manifest::ManifestEditor;
use crate::plugin::PluginManager;
use crate::workspace::{LoadedManifest, WorkspaceDiagnostics, analyze_loaded};

/// Complete read-only diagnosis returned by [`doctor_full`].
pub struct DoctorDiagnosis {
    pub version_drift: Vec<Drift>,
    pub source_version: semver::Version,
    pub workspace: WorkspaceDiagnostics,
}

/// The drift every manifest carries against the source of truth, and the version that source
/// declares — one read of the workspace, handed to everything that reports on it.
///
/// The version travels beside the drift list instead of being read again by the renderer that reports
/// on the same document, because with `runtime = "process"` a second read is a second child process:
/// `cutver doctor` used to pay for its primary manifest twice, once to check every manifest for drift
/// and once to print the dashboard row (S6, #381). Nothing is cached here — the command asks once
/// because it already holds the answer, not because a memo recognised the question.
pub fn doctor(config: &Config) -> Result<(Vec<Drift>, semver::Version), Error> {
    let diag = doctor_full(config)?;
    Ok((diag.version_drift, diag.source_version))
}

/// Reads each manifest once to evaluate version drift and ADR-0017 workspace graph guards.
pub fn doctor_full(config: &Config) -> Result<DoctorDiagnosis, Error> {
    let plugin_manager = Arc::new(PluginManager::from_config(&config.plugins, &config.root_dir)?);
    let (source_entry, source_editor, expected, source_content) =
        current_source_with_content(config, Some(&plugin_manager))?;
    let template_context = once_cell_lazy_template_context(config, &expected);
    let results: Vec<MemberRead<'_>> = config
        .manifest
        .par_iter()
        .filter(|m| m.path != source_entry.path)
        .map(|m| check_member(config, m, template_context.as_ref(), &expected, &plugin_manager))
        .collect::<Result<Vec<_>, Error>>()?;

    let mut version_drift = Vec::new();
    let mut loaded_owned: Vec<OwnedManifest<'_>> = Vec::with_capacity(results.len() + 1);
    loaded_owned.push((source_entry.manifest, source_editor, source_content, expected.clone()));
    for (drift, owned) in results {
        if let Some(d) = drift {
            version_drift.push(d);
        }
        if let Some(item) = owned {
            loaded_owned.push(item);
        }
    }

    let loaded_refs: Vec<LoadedManifest<'_>> = loaded_owned
        .iter()
        .map(|(manifest, editor, content, version)| LoadedManifest {
            manifest,
            editor: editor.as_ref(),
            content: content.as_str(),
            version,
            versioning: config.manifest_versioning(manifest),
        })
        .collect();
    let workspace = analyze_loaded(&config.root_dir, &loaded_refs)?;

    Ok(DoctorDiagnosis {
        version_drift,
        source_version: expected,
        workspace,
    })
}

type OwnedManifest<'a> = (
    &'a crate::config::Manifest,
    Box<dyn ManifestEditor>,
    String,
    semver::Version,
);
type MemberRead<'a> = (Option<Drift>, Option<OwnedManifest<'a>>);

fn check_member<'a>(
    config: &Config,
    m: &'a crate::config::Manifest,
    template_context: Option<&changelog::ReleaseContext>,
    expected: &semver::Version,
    plugin_manager: &Arc<PluginManager>,
) -> Result<MemberRead<'a>, Error> {
    match config.manifest_versioning(m) {
        VersioningMode::Independent => {
            let (editor, content, actual, _inherited) =
                read_effective_manifest(m, &config.root_dir, Some(plugin_manager))?;
            Ok((None, Some((m, editor, content, actual))))
        }
        VersioningMode::Lockstep => {
            if matches!(m.kind, crate::config::ManifestKind::Template { .. }) {
                let drift = template_sink_drift(m, template_context, expected, Some(plugin_manager))?;
                return Ok((drift, None));
            }
            let (editor, content, actual, _inherited) =
                read_effective_manifest(m, &config.root_dir, Some(plugin_manager))?;
            let drift = (actual != *expected).then(|| Drift {
                path: m.path.to_string(),
                expected: expected.to_string(),
                actual: actual.to_string(),
            });
            Ok((drift, Some((m, editor, content, actual))))
        }
    }
}

/// The context a template sink is verified against.
///
/// Only what is recoverable after the fact is filled in: the expected version, its tag and the
/// remote. The commit set is empty and the date is unknown, so a template that interpolates
/// `date` or commit-derived fields can be reported as drifted after the fact. That limit is
/// documented in the manifest reference instead of hidden behind a green check.
fn once_cell_lazy_template_context(config: &Config, expected: &semver::Version) -> Option<changelog::ReleaseContext> {
    let tag = git::tag_name(&config.git.tag_prefix, &expected.to_string());
    let version = expected.to_string();
    let repository = git::remote_url(&config.root_dir);
    Some(changelog::assemble_release_context(changelog::AssembleContextParams {
        version: &version,
        prev_version: None,
        tag: &tag,
        prev_tag: None,
        date: "",
        repository,
        parsed_commits: &[],
        raw_commits: None,
        contributors: Vec::new(),
        first_time_contributors: Vec::new(),
        changelog_config: &config.changelog,
    }))
}

/// Drift for one sink: render the template for `expected` and compare with the file on disk.
fn template_sink_drift(
    m: &crate::config::Manifest,
    context: Option<&changelog::ReleaseContext>,
    expected: &semver::Version,
    plugin_manager: Option<&Arc<PluginManager>>,
) -> Result<Option<Drift>, Error> {
    let path = m.path.to_string();
    let editor = crate::manifest::editor_for_with_manager(m, plugin_manager).map_err(|e| Error::Manifest {
        path: path.clone(),
        source: e,
    })?;
    let Some(template_editor) = editor.as_template() else {
        return Ok(None);
    };
    let Some(context) = context else {
        return Ok(None);
    };
    let rendered = template_editor.render(context).map_err(|e| Error::Manifest {
        path: path.clone(),
        source: e,
    })?;
    let on_disk = match std::fs::read_to_string(m.path.as_str()) {
        Ok(content) => content,
        // A sink that does not exist yet is not drift: the next run generates it.
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Never claim the rendered output differs: an unreadable sink is a different problem, and
        // reporting it as drift would send the operator to regenerate a file they must repair first.
        Err(source) => {
            return Ok(Some(Drift {
                path,
                expected: expected.to_string(),
                actual: format!("cannot be read: {source}"),
            }));
        }
    };
    if rendered == on_disk {
        return Ok(None);
    }
    Ok(Some(Drift {
        path,
        expected: expected.to_string(),
        actual: "template output differs".to_string(),
    }))
}

pub fn doctor_changelog(config: &Config) -> Result<ChangelogDrift, Error> {
    let changelog_path = match &config.changelog.path {
        Some(p) => {
            if Path::new(p).is_absolute() {
                PathBuf::from(p)
            } else {
                config.root_dir.join(p)
            }
        }
        None => config.root_dir.join("CHANGELOG.md"),
    };

    let content = read(&changelog_path)?;
    let prefix = git::TagPrefix::new(&config.git.tag_prefix);
    // The same prefix-aware listing the changelog read surface uses: a heading carries the
    // configured `[git] tag_prefix`, so `## release-1.2.0` names `1.2.0` under `release-`.
    let changelog_versions = changelog::list_versions_with_prefix(&content, &prefix);
    let git_tags = git::list_tags(&config.root_dir, Some(&config.git.tag_prefix))?;

    let changelog_set: HashSet<&str> = changelog_versions.iter().map(String::as_str).collect();
    let mut missing_in_changelog = Vec::new();
    let mut normalized_tags = HashSet::new();

    for tag in &git_tags {
        let Ok(tag_name) = git::TagName::parse(tag) else {
            continue;
        };
        if tag_name.is_floating_major(&prefix) {
            continue;
        }
        let normalized = tag_name.normalize_version(&prefix);
        if !changelog_set.contains(normalized) {
            missing_in_changelog.push(tag.clone());
        }
        normalized_tags.insert(normalized.to_string());
    }

    let mut orphan_sections = Vec::new();
    for version in &changelog_versions {
        if !normalized_tags.contains(version.as_str()) {
            orphan_sections.push(version.clone());
        }
    }

    Ok(ChangelogDrift {
        missing_in_changelog,
        orphan_sections,
    })
}
