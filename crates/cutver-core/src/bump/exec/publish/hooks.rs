//! Thin hook boundary adapters for `bump::exec::publish` to stay under the 400-line ceiling.

use crate::bump::Error;
use crate::bump::exec::hooks;

use super::PublicationScope;

pub(super) fn pre_publish(scope: &PublicationScope<'_>, channel: &str) -> Result<(), Error> {
    hooks::run_pre_publish(
        scope.config,
        scope.plugin_manager,
        scope.interp_ctx,
        scope.version,
        scope.tag,
        scope.commit,
        channel,
        scope.package,
        scope.dry_run,
    )
}

pub(super) fn post_tag(scope: &PublicationScope<'_>, channel: &str) -> Result<(), Error> {
    hooks::run_post_tag(
        scope.config,
        scope.plugin_manager,
        scope.interp_ctx,
        scope.version,
        scope.tag,
        scope.commit,
        channel,
        scope.package,
        scope.dry_run,
    )
}

pub(super) fn post_push(scope: &PublicationScope<'_>, pushed_refs: &[String], channel: &str) -> Result<(), Error> {
    hooks::run_post_push(
        scope.config,
        scope.plugin_manager,
        scope.interp_ctx,
        scope.version,
        scope.tag,
        scope.commit,
        pushed_refs,
        channel,
        scope.package,
        scope.dry_run,
    )
}

pub(super) fn failed(scope: &PublicationScope<'_>, channel: &str, step: &str, err: Error) -> Error {
    hooks::run_on_publish_failed_best_effort(
        scope.config,
        scope.plugin_manager,
        scope.interp_ctx,
        scope.version,
        scope.tag,
        scope.commit,
        channel,
        scope.package,
        step,
        &err,
        scope.dry_run,
    );
    err
}
