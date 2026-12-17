//! `cutver publish`: the closing phase of a release prepared by `bump --defer-publish` (#259).
//!
//! `--json` prints that phase as one compact object on stdout; without it the run prints the plan
//! tree, byte for byte the tree it always printed (S6).

use std::path::Path;

use thiserror::Error;

use crate::bump::{self, PublishRequest, PublishSummary};
use crate::cli::style::Theme;
use crate::cli::tree;
use crate::config;
use crate::plugin::PluginOperation;

use super::dispatch::print_error;
use crate::cli::machine::FailureCode;

#[cfg(test)]
mod tests;

pub fn run_publish(config: &config::Config, request: PublishRequest, json: bool) -> i32 {
    // Refused before the clean-tree guard runs: the guard exempts a declared directory from the
    // tree, because an input is not a change in the tree, and only the request can say whether the
    // path was meant to be notes. A directory can never be.
    if let Some(path) = request.notes_file.as_deref()
        && let Err(rejected) = NotesInput::parse(path, json)
    {
        print_error(FailureCode::Publish, rejected);
        return 1;
    }
    match bump::run_publish(config, &request) {
        Ok(summary) => {
            if json {
                match render_publish_json(&summary) {
                    Ok(object) => println!("{object}"),
                    Err(source) => {
                        print_error(FailureCode::Report, super::bump::ReportError::Serialize { source });
                        return 1;
                    }
                }
            } else {
                // A resume reports the prefix it read as steps it must not repeat, the entry it had
                // to run because nothing attested it, and the `on_post_release` plugins it left
                // alone (#326 D2, S4).
                let resume = request.resume.then(|| resume_lines(&summary));
                // The floating major tag this release deliberately left alone, named where a reader looks for
                // it. A skip that renders as a missing line is what phase 5's resume line exists to prevent
                // (#326 D2, T6).
                let floating_skipped = summary.floating_tag_skipped(config);
                print_publish_summary(&summary, resume.as_deref(), floating_skipped.as_deref());
            }
            crate::cli::ci::on_publish_success(&summary);
            0
        }
        Err(e) => {
            print_error(FailureCode::Publish, e);
            1
        }
    }
}

/// Why `cutver publish` refused the path it was handed as release notes.
///
/// `--notes-file` names one file the closing phase reads and hands to the `on_post_release` plugins.
/// A path that names a directory is not that file: reading it can only fail, and exempting it from
/// the clean-tree guard would hide every change inside it, which is the opposite of what the
/// exemption exists for (#302, #326 S10).
#[derive(Debug, Error)]
enum NotesInput {
    #[error(
        "`--notes-file` names a directory, not a notes file: '{path}'\n  Where: `cutver release publish`, before the clean-tree check and before the tag, the pushes and the publish commands\n  Fix: pass the release-notes file itself (`--notes-file RELEASE_NOTES.md`), or `--notes-file -` to read the notes from standard input. A directory is exempt from the clean-tree check as an input, so accepting it would hide the work inside it. Nothing was tagged, pushed or executed."
    )]
    Directory { path: String },
    #[error(
        "`--notes-file -` cannot be combined with `--json`\n  Where: `cutver release publish --json`, before reading standard input and before the tag, the pushes and the publish commands\n  Fix: pass a release-notes file path (`--notes-file RELEASE_NOTES.md`) instead of `-`. In `--json` mode cutver never reads standard input so a machine caller (such as an MCP server over stdio) cannot have its protocol stream consumed. Nothing was tagged, pushed or executed."
    )]
    StreamInMachineMode,
}

impl NotesInput {
    /// Accepts the path the caller declared, unless it names a directory or asks to read stdin in
    /// `--json` mode (`#324` S7).
    fn parse(path: &Path, json: bool) -> Result<(), Self> {
        if json && path == Path::new("-") {
            return Err(Self::StreamInMachineMode);
        }
        if path.is_dir() {
            return Err(Self::Directory {
                path: path.display().to_string(),
            });
        }
        Ok(())
    }
}

fn plan_header(summary: &PublishSummary, theme: &Theme, resume: Option<&[String]>) -> String {
    let resumed = resume.is_some();
    let (icon, title) = if summary.dry_run {
        let title = if resumed { "Resume Plan" } else { "Publish Plan" };
        (theme.info_icon(), title)
    } else if resumed {
        // A resume repeats the closing steps of a release an earlier run started; it is not a fresh
        // publication, so it says what it is instead of claiming one (#326 S4, D2).
        (theme.success_icon(), "Resumed")
    } else {
        (theme.success_icon(), "Published")
    };
    let tag = theme.accent(&summary.tag);
    let commit = theme.muted(&summary.commit);
    format!("{icon} {title}: {tag} at {commit}")
}

/// The lines a resume adds to its own section: the two steps its evidence cannot show it repeated,
/// which `[publish] commands` entry it had to run because nothing attested it, and which
/// `on_post_release` plugins it left alone (#326 D2, S4).
fn resume_lines(summary: &PublishSummary) -> Vec<String> {
    let mut lines = vec![
        "repeated only the steps that are harmless to repeat: the release tag, its push, the floating major tag and the gates".to_string(),
        "a tag, a push or a floating major tag already in place was left as it was".to_string(),
        commands_line(summary),
    ];
    // A plugin the channel attests is one this resume left alone; one nothing attests is dispatched,
    // and a dispatch that happened must not read as an omission (#326 S3, S6).
    lines.push(if summary.post_release_dispatched.is_empty() {
        left_alone_line(&summary.post_release_left_alone)
    } else {
        dispatched_line(&summary.post_release_dispatched)
    });
    lines
}

/// The line naming the `on_post_release` plugins this resume dispatched, and why it was its step to
/// take (#326 S6).
fn dispatched_line(dispatched: &[String]) -> String {
    let mut names = dispatched.to_vec();
    names.sort();
    let named: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    format!(
        "`on_post_release` dispatched: {}, because the gate channel holds no 'post-release' success record for this commit",
        named.join(", ")
    )
}

/// The line S4 asks for: the command this resume runs, named, and the fact that nothing attested it.
///
/// The phase answers where the attested prefix ended (``resume_from``), so the same line serves the
/// real run and the rehearsal: a `--dry-run` runs none of those entries but must still name the one
/// the real resume takes, because that is the plan it reports.
fn commands_line(summary: &PublishSummary) -> String {
    let Some(position) = summary.resume_from else {
        return format!(
            "every `[publish] commands` entry is attested for {}, so this resume runs none of them",
            summary.commit
        );
    };
    let command = summary
        .publish_commands
        .get(position - 1)
        .map(String::as_str)
        .unwrap_or_default();
    format!(
        "`[publish] commands` entry {position} ('{command}') was not attested for {}, so this resume runs it and every entry after it",
        summary.commit
    )
}

/// The section one resume adds, in the order `publish::finalize` reached each step.
fn publish_sections(
    summary: &PublishSummary,
    theme: &Theme,
    resume: Option<&[String]>,
    floating_skipped: Option<&str>,
) -> Vec<(&'static str, Vec<String>)> {
    let mut sections = vec![("Tag", vec![theme.accent(&summary.tag)])];
    if let Some(floating) = &summary.floating_tag {
        sections.push(("Floating tag", vec![theme.accent(floating)]));
    }
    // The other half of the same step, and the reason it is not a missing line: a release that
    // deliberately left the floating major tag alone says so where it names the tag it moved
    // (#326 T6, ADR-0005).
    if let Some(skipped) = floating_skipped {
        sections.push((tree::STABLE_ONLY, vec![skipped.to_string()]));
    }
    if let Some(command) = &summary.publish_push_command {
        let pushes = command.split(" && ").map(str::to_string).collect();
        sections.push(("Push", pushes));
    }
    if !summary.publish_commands.is_empty() {
        sections.push(("Commands", summary.publish_commands.clone()));
    }
    if let Some(lines) = resume {
        sections.push(("Resume", lines.to_vec()));
    }
    sections
}

/// The `Resume` line naming the `on_post_release` plugins this run left alone (#326 D2).
///
/// The names come from the summary: the dispatch is the one place that knows the phase, so it returns
/// what it skipped instead of the runner loading a second manager to ask the same question.
fn left_alone_line(left_alone: &[String]) -> String {
    let event = PluginOperation::OnPostRelease.as_str();
    if left_alone.is_empty() {
        return format!("`{event}` not dispatched: this workspace declares no plugin for that event");
    }
    let mut names = left_alone.to_vec();
    names.sort();
    let named: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    format!(
        "`{event}` not dispatched: {} left alone, because a plugin may already have run in the attempt this resume continues (`cutver release publish` without `--resume` dispatches it)",
        named.join(", ")
    )
}

/// Renders the closing phase as a tree, using the same glyphs as the release plan.
pub fn render_publish_plan(
    summary: &PublishSummary,
    theme: &Theme,
    resume: Option<&[String]>,
    floating_skipped: Option<&str>,
) -> String {
    let mut out = plan_header(summary, theme, resume);
    let sections = publish_sections(summary, theme, resume, floating_skipped);
    let total = sections.len();
    for (index, (title, items)) in sections.iter().enumerate() {
        for line in tree::render_section_with_items(title, items, index + 1 == total) {
            out.push('\n');
            out.push_str(&line);
        }
    }
    out
}

pub fn print_publish_summary(summary: &PublishSummary, resume: Option<&[String]>, floating_skipped: Option<&str>) {
    let theme = Theme::stdout();
    if summary.dry_run {
        println!("{}\n", tree::render_simulation_banner(&theme));
    }
    println!("{}", render_publish_plan(summary, &theme, resume, floating_skipped));
}

/// The machine-readable result of a closing phase (#404 S1).
///
/// Field order is part of the contract, so the shape is a struct rather than a map; `src/cli/json.rs`
/// owns the `schemaVersion` this object opens with. Payload keys are snake_case, like `ReleasePlan`
/// and the release result.
///
/// A `--dry-run` changes the values and never the keys (S5): every field that reports an action says
/// the run did not do it, which is how `src/cli/ci/fields.rs` already words the same facts for the CI
/// channel. The push list, the floating-tag move and the command exit codes are the three that read
/// `dry_run`, because a rehearsal fills them from the plan it printed.
#[derive(serde::Serialize)]
struct PublishJson<'a> {
    tag: &'a str,
    commit: &'a str,
    dry_run: bool,
    tag_skipped: bool,
    pushed_refs: &'a [String],
    floating_tag: Option<&'a str>,
    floating_tag_moved: bool,
    publish_commands: Vec<CommandJson<'a>>,
    post_release: PostReleaseJson<'a>,
}

/// One `[publish] commands` result: its 1-based position, the command as it was rendered, and the
/// code its child exited with. `exit_code` is `null` for a dry run, which ran none, and for an entry a
/// resume left alone because the gate channel attests it (#326 S4).
#[derive(serde::Serialize)]
struct CommandJson<'a> {
    position: usize,
    command: &'a str,
    exit_code: Option<i32>,
}

/// The `on_post_release` outcome: the plugins the phase dispatched, and the ones a resume left alone
/// because a plugin is arbitrary code that may already have run in the attempt it continues.
#[derive(serde::Serialize)]
struct PostReleaseJson<'a> {
    dispatched: &'a [String],
    left_alone: &'a [String],
}

/// Renders the closing phase as the compact object `--json` prints: one line, `schemaVersion` first.
fn render_publish_json(summary: &PublishSummary) -> Result<String, serde_json::Error> {
    let published = !summary.dry_run;
    let fields = PublishJson {
        tag: &summary.tag,
        commit: &summary.commit,
        dry_run: summary.dry_run,
        tag_skipped: summary.tag_skipped,
        pushed_refs: if published { summary.push_refs.as_slice() } else { &[] },
        floating_tag: summary.floating_tag.as_deref(),
        floating_tag_moved: published && summary.floating_tag.is_some(),
        publish_commands: summary
            .publish_command_results
            .iter()
            .map(|result| CommandJson {
                position: result.position,
                command: &result.command,
                exit_code: if published { result.exit_code } else { None },
            })
            .collect(),
        post_release: PostReleaseJson {
            dispatched: &summary.post_release_dispatched,
            left_alone: &summary.post_release_left_alone,
        },
    };
    serde_json::to_string(&crate::contract::Versioned::new(&fields))
}
