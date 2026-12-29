//! The `[publish] commands` step of the closing phase, out of the facade to stay under the source
//! ceiling (Pillar V.4). The entries run in declaration order, each one interpolated, and a failure
//! names the release it happened over.
//!
//! #326 S2: this is the only place a command runs, so it is the only honest place to attest one. The
//! record is written the moment an entry exits 0 and before the next entry starts, which is what makes
//! the gate channel a run record instead of a plan nobody can produce.

use crate::bump::Error;
use crate::bump::exec::command::publish::PublishCommand;
use crate::bump::exec::command::{format_command, run_publish_command};

use super::{Phase, PublicationScope, resume};

/// What the `[publish] commands` step produced: one result per declared entry, in declaration order,
/// where a resume started running (#326 S4), and how many children it really spawned.
pub(super) struct Ran {
    pub results: Vec<PublishCommand>,
    /// The 1-based entry a resume started from because nothing attested it. `None` means either that
    /// this was not a resume or that it found nothing left to run: it names an entry for the S4 line
    /// and answers no other question, so a count must never be derived from it.
    pub resume_from: Option<usize>,
    /// The entries this invocation really executed: a dry run runs none, and the attested prefix a
    /// resume skips is not counted. Counted here because this is the only code that spawns a child.
    pub executed: usize,
}

/// Runs every declared entry the evidence says has not run yet and records the code each child
/// exited with (#404 S1). A dry run renders the command and runs nothing, so a rehearsal reports what
/// it would execute — the same entry the real run starts from, named as such.
pub(super) fn run(scope: &PublicationScope<'_>) -> Result<Ran, Error> {
    // S4: the attested prefix is a list of steps a resume must not repeat, and it starts at the first
    // entry nothing attests. Every other phase starts at the first entry.
    let total = scope.config.publish.commands.len();
    let from = match scope.phase {
        Phase::Resuming => resume::first_unattested(scope.config, scope.commit, scope.package)?,
        Phase::Inline | Phase::Closing => 1,
    };
    let mut ran = Ran {
        results: Vec::new(),
        resume_from: matches!(scope.phase, Phase::Resuming)
            .then_some(from)
            .filter(|from| *from <= total),
        executed: 0,
    };
    for (index, cmd) in scope.config.publish.commands.iter().enumerate() {
        let position = index + 1;
        let formatted = format_command(cmd, scope.interp_ctx)?;
        let mut exit_code = None;
        if position >= from && !scope.dry_run {
            // The last step of a run whose commit and tag already exist, so the failure carries
            // them: it must never look like a failure before anything landed.
            let run = run_publish_command(&formatted, &scope.config.root_dir, scope.config.publish.default_timeout);
            exit_code = run.map_err(|source| Error::PublishAfterCommit {
                commit: scope.commit.to_string(),
                tag: scope.tag.to_string(),
                source: Box::new(source),
            })?;
            // Written before the next entry starts, and only for an entry that exited 0: the failure
            // above returns first, so nothing attests an entry that did not finish (S2).
            resume::record_command(scope.config, scope.commit, position, scope.package)?;
            ran.executed += 1;
        }
        ran.results.push(PublishCommand {
            position,
            command: formatted,
            exit_code,
        });
    }
    Ok(ran)
}
