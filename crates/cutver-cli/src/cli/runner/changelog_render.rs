//! `cutver changelog render`: preview release notes for a commit range without writing disk (ADR-0023).

use std::path::Path;

use serde::Serialize;

use crate::cli::machine::FailureCode;
use crate::config;
use crate::contract::Versioned;
use crate::git;
use crate::warnings::WarningSink;

use super::changelog_context::{load_optional_config, load_template_file, resolve_prefix};
use super::dispatch::print_error;

#[derive(Serialize)]
struct RenderCommitDoc {
    short_hash: String,
    kind: Option<String>,
    scope: Option<String>,
    breaking: bool,
    description: String,
}

#[derive(Serialize)]
struct RenderDoc {
    version: String,
    from: Option<String>,
    to: String,
    commit_count: usize,
    commits: Vec<RenderCommitDoc>,
    rendered: String,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_render(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    version: &str,
    from: Option<&str>,
    to: Option<&str>,
    template: Option<&Path>,
    json: bool,
) -> i32 {
    let cfg = match load_optional_config(warnings, root, config_override) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root_dir = cfg
        .as_ref()
        .map(|c| c.root_dir.clone())
        .or_else(|| root.map(Path::to_path_buf))
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    let prefix = resolve_prefix(cfg.as_ref());
    let resolved_from = from
        .map(str::to_string)
        .or_else(|| git::latest_tag(&root_dir, Some(&prefix)).ok().flatten());
    let resolved_to = to.unwrap_or("HEAD").to_string();
    let args = git::range_args(resolved_from.as_deref(), &resolved_to);
    let raw_commits = match git::run_log_checked(&root_dir, &args) {
        Ok(list) => list,
        Err(err) => {
            print_error(FailureCode::Changelog, format!("failed to read commit range: {err}"));
            return 1;
        }
    };
    let messages: Vec<String> = raw_commits.iter().map(|c| c.message.clone()).collect();
    let (_bump, parsed) = crate::conventional::parse_and_deduce_bump(&messages);
    let rendered = match render_notes(
        warnings,
        root,
        config_override,
        cfg.as_ref(),
        &root_dir,
        version,
        &prefix,
        &raw_commits,
        &parsed,
        template,
    ) {
        Ok(text) => text,
        Err(msg) => {
            print_error(FailureCode::Changelog, msg);
            return 1;
        }
    };
    if !json {
        print!("{rendered}");
        return 0;
    }
    let commits = raw_commits
        .iter()
        .zip(parsed.iter())
        .map(|(raw, parsed_c)| RenderCommitDoc {
            short_hash: raw.short_hash.clone(),
            kind: Some(format!("{:?}", parsed_c.commit_type).to_lowercase()),
            scope: parsed_c.scope.clone(),
            breaking: parsed_c.is_breaking,
            description: parsed_c.description.clone(),
        })
        .collect();
    let doc = RenderDoc {
        version: version.to_string(),
        from: resolved_from,
        to: resolved_to,
        commit_count: parsed.len(),
        commits,
        rendered,
    };
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Changelog, format!("failed to render JSON: {err}"));
            1
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_notes(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<&Path>,
    cfg: Option<&config::Config>,
    root_dir: &Path,
    version: &str,
    prefix: &str,
    raw_commits: &[git::RawCommit],
    parsed: &[crate::conventional::ConventionalCommit],
    template: Option<&Path>,
) -> Result<String, String> {
    if let Some(tpl_path) = template {
        let tpl = load_template_file(warnings, root, config_override, tpl_path)?;
        let default_cfg = config::Changelog::default();
        let changelog_config = cfg.map(|c| &c.changelog).unwrap_or(&default_cfg);
        let bare = version.trim_start_matches('v');
        let tag = format!("{prefix}{bare}");
        let date = crate::changelog::format_date(std::time::SystemTime::now());
        let ctx = crate::changelog::assemble_release_context(crate::changelog::AssembleContextParams {
            version: bare,
            prev_version: None,
            tag: &tag,
            prev_tag: None,
            date: &date,
            repository: git::remote_url(root_dir),
            parsed_commits: parsed,
            raw_commits: Some(raw_commits),
            contributors: Vec::new(),
            first_time_contributors: Vec::new(),
            changelog_config,
        });
        return crate::changelog::render_template(&tpl, &ctx).map_err(|e| e.to_string());
    }
    let mut out = format!("## {version}\n\n");
    for (raw, commit) in raw_commits.iter().zip(parsed.iter()) {
        let mark = if commit.is_breaking { "!" } else { "" };
        out.push_str(&format!("- {}{mark} ({})\n", commit.description, raw.short_hash));
    }
    Ok(out)
}
