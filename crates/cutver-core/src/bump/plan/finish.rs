//! Stage 2 of the release computation: the release scope, the manifest changes, the changelog entry
//! and the phase list `cutver plan` reports.
//!
//! A sibling file so every module under `crates/cutver-core/src/bump/plan/` stays inside the module budget; the entry
//! point is still [`ReleasePlan::finish`], called by the pipeline and by `cutver plan` alike.

use crate::bump::Error;
use crate::bump::exec::{
    ChangelogPlanParams, assemble_scope, compute, format_command, prepare_changelog, preview_notes,
};
use crate::config::Config;
use crate::config::artifact::matched_counts;
use crate::config::gates;

use super::document::relative;
use super::guards::NAMED_NOTHING;
use super::{ComputeRequest, PlanChangelog, PlanManifest, PlanPhase, ReleasePlan};

use serde::Serialize;

impl ReleasePlan {
    /// Stage 2: the release scope, the manifest changes and the changelog entry.
    ///
    /// Runs after the steps a real run performs between the two stages (`[preflight]`, `on_pre_bump`,
    /// `[hooks] pre_bump`), so the changelog is still read after them and never before.
    pub(crate) fn finish(mut self, config: &Config, request: ComputeRequest<'_>) -> Result<Self, Error> {
        let is_independent_all =
            self.package_name.is_none() && config.workspace.release_units == crate::config::ReleaseUnits::Independent;
        let is_single_package = self.package_name.is_some();
        let active_changelog = self
            .package_changelog_path
            .as_deref()
            .or(config.changelog.path.as_deref());
        let cl_params = ChangelogPlanParams {
            config,
            repo: &config.root_dir,
            current: &self.current_version,
            next: &self.next_version,
            tag: &self.tag,
            release_date: &self.release_date,
            auto_commits: self.auto_commits.take(),
            dry_run: !request.mode.writes_changelog(),
            first_release: self.first_release,
            plugin_manager: self.plugin_manager.as_deref(),
            scope: None,
            prev_tag_override: self.prev_tag.as_deref(),
            changelog_path_override: self.package_changelog_path.as_deref(),
            tag_prefix: &self.tag_prefix,
            flat_package_body: is_single_package,
        };
        if is_independent_all && request.mode.read_only() {
            self.notes = String::new();
            self.changelog = active_changelog.map(|path| PlanChangelog {
                path: relative(path, &config.root_dir),
                prepends: self.next_version.to_string(),
            });
            self.artifacts = plan_artifacts(config)?;
            self.gates = plan_gates(config, &self.commit);
            self.phases = self.derive_phases(config)?;
            return Ok(self);
        }
        let scope = assemble_scope(&cl_params)?;
        // The release scope is assembled before manifests are computed, so a template sink renders
        // with the same context the changelog will use.
        let computed = match self.package_name.as_deref() {
            Some(name) => {
                let unit =
                    crate::bump::exec::package::resolve_package_unit(config, name, self.plugin_manager.as_ref())?;
                crate::bump::exec::cascade::compute_for_package(
                    config,
                    unit.manifest,
                    &unit.name,
                    &self.next_version,
                    self.plugin_manager.as_ref(),
                )?
            }
            None => compute(
                config,
                &self.next_version,
                Some(&scope.context),
                self.plugin_manager.as_ref(),
            )?,
        };
        self.changes = computed.changes;
        self.target_versions = computed.target_versions;
        self.manifests = self
            .changes
            .iter()
            .map(|change| {
                let to = self.target_versions.get(&change.path).unwrap_or(&self.next_version);
                PlanManifest {
                    path: relative(&change.path, &config.root_dir),
                    from: change.old.to_string(),
                    to: to.to_string(),
                }
            })
            .collect();
        let cl_params = ChangelogPlanParams {
            scope: Some(scope),
            ..cl_params
        };
        self.changelog = active_changelog.map(|path| PlanChangelog {
            path: relative(path, &config.root_dir),
            prepends: self.next_version.to_string(),
        });
        if request.mode.read_only() {
            let path = active_changelog
                .map(str::to_string)
                .unwrap_or_else(|| NAMED_NOTHING.to_string());
            self.notes = preview_notes(cl_params)?.ok_or(Error::PlanNotes {
                path,
                tag: self.tag.clone(),
                reason: "the changelog renders no entry this release could prepend".to_string(),
            })?;
            self.publish_commands = config
                .publish
                .commands
                .iter()
                .map(|command| format_command(command, &self.interp_ctx))
                .collect::<Result<Vec<_>, _>>()?;
            self.artifacts = plan_artifacts(config)?;
            self.gates = plan_gates(config, &self.commit);
            self.phases = self.derive_phases(config)?;
        } else {
            let plan = prepare_changelog(cl_params)?;
            self.warnings.extend(plan.warnings.clone());
            self.changelog_plan = Some(plan);
        }
        Ok(self)
    }

    /// The release in order, derived from what the plan already decided (#326 S6).
    ///
    /// Every step names data this computation holds — the preflight steps it planned, the manifests it
    /// computes, the tag this run would create — so the phase list cannot describe a pipeline that is
    /// not the one `bump` runs.
    pub(super) fn derive_phases(&self, config: &Config) -> Result<Vec<PlanPhase>, Error> {
        let mut validate = Vec::new();
        if config.git.require_clean_tree {
            validate.push("working tree is clean".to_string());
        }
        if let Some(branch) = &config.git.require_branch {
            validate.push(format!("on branch '{branch}'"));
        }
        validate.push(format!("tag '{}' is a valid git ref", self.tag));
        validate.push(format!("release tag '{}' is free locally and on 'origin'", self.tag));
        for step in &self.preflight {
            let skipped = if step.skipped { " (skipped)" } else { "" };
            validate.push(format!("preflight {}: {}{skipped}", step.name, step.command));
        }

        let mut mutate = Vec::new();
        if let Some(raw) = &config.hooks.pre_bump {
            let command = format_command(&raw.commands().join(" && "), &self.interp_ctx)?;
            mutate.push(format!("hook pre_bump: {command}"));
        }
        for manifest in &self.manifests {
            mutate.push(format!(
                "manifest {}: {} -> {}",
                manifest.path, manifest.from, manifest.to
            ));
        }
        if let Some(changelog) = &self.changelog {
            mutate.push(format!("changelog {}: prepend {}", changelog.path, changelog.prepends));
        }
        if let Some(raw) = &config.hooks.post_bump {
            let command = format_command(&raw.commands().join(" && "), &self.interp_ctx)?;
            mutate.push(format!("hook post_bump: {command}"));
        }
        mutate.push(format!("commit: {}", self.commit_message));

        let mut publish = vec![format!("tag {} (annotated)", self.tag)];
        if config.publish.push {
            if let Some(branch) = &self.branch {
                publish.push(format!("push branch '{branch}'"));
            }
            publish.push(format!("push tag '{}'", self.tag));
        }
        if let Some(floating) = &self.floating_tag {
            publish.push(format!("move floating major tag '{floating}'"));
            if config.publish.push {
                publish.push(format!("force-push tag '{floating}'"));
            }
        }
        publish.extend(
            self.publish_commands
                .iter()
                .map(|command| format!("publish: {command}")),
        );

        Ok(vec![
            PlanPhase {
                name: "validate".to_string(),
                mutates: false,
                steps: validate,
            },
            PlanPhase {
                name: "mutate".to_string(),
                mutates: true,
                steps: mutate,
            },
            PlanPhase {
                name: "publish".to_string(),
                mutates: true,
                steps: publish,
            },
        ])
    }

    /// The tree renderer's view of the document: the plan, in the shape the dry run already prints.
    pub fn summary(&self) -> crate::bump::Summary {
        crate::bump::Summary {
            source: self.source.clone(),
            current: self.current_version.clone(),
            next: self.next_version.clone(),
            dry_run: true,
            preflight: self.preflight.clone(),
            touched: self
                .manifests
                .iter()
                .map(|manifest| crate::bump::Touched {
                    path: manifest.path.clone(),
                    old: manifest.from.clone(),
                    new: manifest.to.clone(),
                })
                .collect(),
            changelog: self.changelog.as_ref().map(|changelog| changelog.path.clone()),
            commit_message: self.commit_message.clone(),
            commit: self.commit.clone(),
            tag: self.tag.clone(),
            tag_skipped: false,
            floating_tag: self.floating_tag.clone(),
            pre_bump: None,
            post_bump: None,
            warnings: self.warnings.clone(),
            publish_push: self.publish_push,
            publish_push_command: None,
            publish_commands: self.publish_commands.clone(),
            deferred: false,
            rationale: self.rationale.clone(),
            root_dir: Some(self.root_dir.clone()),
            notes: None,
        }
    }
}

/// The document's gate entries: every gate the release requires, in declaration order, carrying the
/// conclusion an attestation records for the commit this plan reports (#326 S11).
///
/// A gate with no attestation for that commit is reported, not omitted: a CI job reads the gate list
/// and its state from one place, which is the whole point of asking before the tag exists.
fn plan_gates(config: &Config, commit: &str) -> Vec<PlanGate> {
    config
        .gates
        .require
        .iter()
        .map(|gate| {
            let attested = gates::read(config, gate).filter(|attested| attested.covers(commit));
            PlanGate {
                name: gate.to_string(),
                conclusion: attested.as_ref().map(|attested| attested.conclusion.as_str()),
                commit: attested.as_ref().map(|attested| attested.commit.clone()),
                verified_at: attested.as_ref().map(|attested| attested.verified_at.clone()),
                run: attested.as_ref().and_then(|attested| attested.run.clone()),
            }
        })
        .collect()
}

/// The document's artifact entries: each declaration plus the count its glob matches right now.
///
/// A plan never blocks on a missing artifact (#326 S4, L7): the workflow builds the assets after it
/// plans, so the count is the honest answer and a verdict would be a lie.
fn plan_artifacts(config: &Config) -> Result<Vec<PlanArtifact>, Error> {
    let counts = matched_counts(config)?;
    Ok(config
        .artifact
        .iter()
        .zip(counts)
        .map(|(artifact, matched)| PlanArtifact {
            glob: artifact.glob.clone(),
            at_least: artifact.at_least,
            description: artifact.description.clone(),
            matched,
        })
        .collect())
}

/// One declared artifact plus what the plan observes at plan time (#326 S4).
///
/// `matched` is a count, not a verdict: the assets are built after the plan, so a blocker here
/// would describe a state the workflow never sees (L7).
#[derive(Debug, Serialize)]
pub struct PlanArtifact {
    pub glob: String,
    pub at_least: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub matched: usize,
}

/// One gate the release requires, plus what the gate channel says about the commit this plan reports
/// (#326 S11).
///
/// The four attested fields are `null` together when no attestation covers that commit: a plan
/// reports the state of the commit it reports, never of another one, and it never blocks on a gate —
/// `publish --require-gate` is where a verdict becomes a refusal.
#[derive(Debug, Serialize)]
pub struct PlanGate {
    pub name: String,
    pub conclusion: Option<&'static str>,
    pub commit: Option<String>,
    pub verified_at: Option<String>,
    pub run: Option<String>,
}
