//! The `[publish] commands` step of the closing phase, out of the facade to stay under the source
//! ceiling (Pillar V.4). Behaviour is unchanged: the entries run in declaration order, each one
//! interpolated, and a failure names the release it happened over.

use crate::bump::Error;
use crate::bump::exec::command::publish::PublishCommand;
use crate::bump::exec::command::{format_command, run_publish_command};

use super::PublicationScope;

/// Runs every declared entry and records the code each child exited with (#404 S1). A dry run
/// renders the command and runs nothing, so a rehearsal reports what it would execute.
pub(super) fn run(scope: &PublicationScope<'_>) -> Result<Vec<PublishCommand>, Error> {
    let mut results = Vec::new();
    for (index, cmd) in scope.config.publish.commands.iter().enumerate() {
        let formatted = format_command(cmd, scope.interp_ctx)?;
        let mut exit_code = None;
        if !scope.dry_run {
            // The last step of a run whose commit and tag already exist, so the failure carries
            // them: it must never look like a failure before anything landed.
            let run = run_publish_command(&formatted, &scope.config.root_dir, scope.config.publish.default_timeout);
            exit_code = run.map_err(|source| Error::PublishAfterCommit {
                commit: scope.commit.to_string(),
                tag: scope.tag.to_string(),
                source: Box::new(source),
            })?;
        }
        results.push(PublishCommand {
            position: index + 1,
            command: formatted,
            exit_code,
        });
    }
    Ok(results)
}
