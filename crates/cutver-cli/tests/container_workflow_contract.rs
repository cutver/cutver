//! Contract tests binding `.github/workflows/container.yml` to the release it publishes.
//!
//! The invariant: a release tag must never exist before the image's smoke has passed. The build
//! therefore pushes only a rehearsal ref, and promotion retags the digest the smoke pulled. #259
//! found the ordering inverted — the build pushed the semver tags and `latest` in the same step
//! that produced the digest, so the smoke ran against an image users could already pull under its
//! release tag and a red smoke retracted nothing. The workflow cannot be run from a test, but every
//! coupling that would silently publish unverified bytes is text-visible: exact lines, per-job
//! slices, and one named regression per assertion.
//!
//! Second invariant (T7, ADR-0005/D3): a prerelease image publishes exactly its own version. The
//! workflow triggers on `release: published` with no prerelease filter, so the discrimination lives in
//! `docker/metadata-action`'s per-rule `enable=` attribute — every rule but the `{{version}}` rule is
//! gated on the release's own flag. A stable release therefore keeps every tag it emitted before the
//! gate, which [`a_stable_release_still_emits_the_tag_set_it_emitted_before_the_prerelease_gate`]
//! proves by stripping the gate back off and comparing byte for byte.
//!
//! Third invariant (T9, S10): there is one image, the plugin-enabled build, and both tag series —
//! `latest`, `:<version>`, `:<major>.<minor>`, `:<major>`, branch and commit, plus `:plugins`,
//! `:<version>-plugins` and `:<major>.<minor>-plugins` — resolve to its one digest, so
//! `docker pull ghcr.io/cutver/cutver:latest` and `docker pull ghcr.io/cutver/cutver:plugins` are the
//! same image. The lean build job and its smoke are deleted rather than left dormant, so
//! [`the_container_workflow_builds_and_smokes_one_image`] pins the job list itself: a job that
//! reappears beside the survivors is a second image published from the same repository.

use std::path::PathBuf;

fn repo_text(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(relative);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    // Git checks these files out with CRLF on Windows. Line endings are a checkout setting, not
    // content, so every assertion in this file compares normalised text.
    raw.replace("\r\n", "\n")
}

const CONTAINER: &str = ".github/workflows/container.yml";

/// The one image's build job. It keeps its `-plugins` id: the feature set it compiles is what the id
/// names, and it is the only job here that publishes anything.
const BUILD: &str = "build-and-push-plugins";
/// The one image's smoke job.
const SMOKE: &str = "smoke-plugins";
/// The one job declaring the release tags.
const RELEASE_TAG_JOB: &str = "promote";
/// The promotion step declaring the release tags. Both tag series are declared in this one step, so
/// a rule slice narrower than the step would compare half of the tags.
const RELEASE_TAG_STEP: &str = "Extract release tags";

/// Every job in the file, in declaration order: the pull-request rehearsal, one publishing build, its
/// smoke, and the promotion. The lean `build-and-push` and `smoke` jobs are gone (T9, S10), so an entry
/// appearing here is a second image under either tag series.
const JOBS: [&str; 4] = ["build-pull-request", BUILD, SMOKE, RELEASE_TAG_JOB];

/// Every rule the promotion must declare, in order, `enable=` attribute included (T7), both tag series
/// in the order they are written. `{{version}}` and `{{version}}-plugins` are the one rule per series
/// with no gate: a prerelease must exist under its own version, in both series. Every other rule is
/// gated on `github.event.release.prerelease` except `type=ref,event=branch`, which a release event's
/// tag ref cannot match, so it emits nothing with or without a gate.
const RELEASE_RULES: [&str; 9] = [
    "type=semver,pattern={{version}}",
    "type=semver,pattern={{major}}.{{minor}},enable=${{ !github.event.release.prerelease }}",
    "type=semver,pattern={{major}},enable=${{ !github.event.release.prerelease }}",
    "type=raw,value=latest,enable=${{ (github.event_name == 'release' || github.ref == 'refs/heads/main') && !github.event.release.prerelease }}",
    "type=ref,event=branch",
    "type=sha,enable=${{ !github.event.release.prerelease }}",
    "type=semver,pattern={{version}}-plugins",
    "type=semver,pattern={{major}}.{{minor}}-plugins,enable=${{ !github.event.release.prerelease }}",
    "type=raw,value=plugins,enable=${{ !github.event.release.prerelease }}",
];

/// The same rules, in the same order, as this workflow declared them before T7. Stripping the gate from
/// the current rules must reproduce this list byte for byte — that is what proves a stable release still
/// emits exactly the tag set it emitted before.
const RELEASE_RULES_BEFORE_GATE: [&str; 9] = [
    "type=semver,pattern={{version}}",
    "type=semver,pattern={{major}}.{{minor}}",
    "type=semver,pattern={{major}}",
    "type=raw,value=latest,enable=${{ github.event_name == 'release' || github.ref == 'refs/heads/main' }}",
    "type=ref,event=branch",
    "type=sha",
    "type=semver,pattern={{version}}-plugins",
    "type=semver,pattern={{major}}.{{minor}}-plugins",
    "type=raw,value=plugins",
];

/// The offset just past `jobs:` in the container workflow.
fn container_jobs_at(workflow: &str) -> usize {
    const MARKER: &str = "\njobs:\n";
    workflow
        .find(MARKER)
        .unwrap_or_else(|| panic!("{CONTAINER} must declare a `jobs:` section"))
        + MARKER.len()
}

/// A two-space `key:` line that opens a job, as opposed to the four-space keys inside one.
fn is_container_job_key(line: &str) -> bool {
    line.strip_prefix("  ")
        .is_some_and(|rest| !rest.starts_with(' ') && !rest.trim().is_empty() && !rest.starts_with('#'))
}

/// Every job id declared under `jobs:`, in order.
fn container_job_ids(workflow: &str) -> Vec<String> {
    workflow[container_jobs_at(workflow)..]
        .lines()
        .filter(|line| is_container_job_key(line))
        .filter_map(|line| line.strip_suffix(':'))
        .map(|id| id.trim().to_string())
        .collect()
}

/// One job body as lines: from its two-space key to the next job key. Anchored on the exact key, so
/// a `needs:` entry or a step name mentioning the job cannot stand in for the job itself.
fn container_job<'a>(workflow: &'a str, id: &str) -> Vec<&'a str> {
    let body: Vec<&str> = workflow[container_jobs_at(workflow)..].lines().collect();
    let key = format!("  {id}:");
    let start = body
        .iter()
        .position(|line| *line == key)
        .unwrap_or_else(|| panic!("{CONTAINER} must declare the `{id}` job"));
    body[start + 1..]
        .iter()
        .copied()
        .take_while(|line| !is_container_job_key(line))
        .collect()
}

/// The rules a `docker/metadata-action` invocation in a job body declares: its twelve-space
/// `type=` lines. `cache-from:`/`cache-to:` sit at ten spaces, so a cache backend never reads as a
/// tag rule.
fn container_tag_rules(job: &[&str]) -> Vec<String> {
    job.iter()
        .filter_map(|line| line.strip_prefix("            "))
        .filter(|rule| rule.starts_with("type="))
        .map(str::to_string)
        .collect()
}

/// One step's lines inside a job body: from `      - name: <name>` to the next step. The job holds the
/// metadata invocation and the retag `run:` step, so the rules have to be sliced per step rather than
/// per job.
fn container_step<'a>(job: &[&'a str], name: &str) -> Vec<&'a str> {
    let marker = format!("      - name: {name}");
    let start = job
        .iter()
        .position(|line| *line == marker.as_str())
        .unwrap_or_else(|| panic!("the job must declare a step `{name}`"));
    job[start + 1..]
        .iter()
        .copied()
        .take_while(|line| !line.starts_with("      - "))
        .collect()
}

/// The job ids on one job's `needs:`, scalar or inline list.
fn container_needs(job: &[&str]) -> Vec<String> {
    let line = job
        .iter()
        .find(|line| line.starts_with("    needs:"))
        .unwrap_or_else(|| panic!("the job must declare `needs:`, or it runs before what it reads"));
    let value = line
        .trim()
        .strip_prefix("needs:")
        .map(str::trim)
        .unwrap_or_else(|| panic!("unexpected `needs:` line `{line}`"));
    list_elements(value).into_iter().map(str::to_string).collect()
}

/// The elements of a `needs:` value written either as `[a, b]` or as one bare job id.
fn list_elements(value: &str) -> Vec<&str> {
    let inner = value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(value);
    inner.split(',').map(str::trim).filter(|id| !id.is_empty()).collect()
}

/// T9 (S10): "One image, built with the runtime."
///
/// The lean `build-and-push` job, its `smoke` and its own promotion are deleted, not left dormant: a
/// second publishing job would rebuild the same commit under a second tag series, and the two series
/// would stop resolving to one digest. The job list is the shortest thing that can say so, and it
/// fails on the pull request that adds either job back.
#[test]
fn the_container_workflow_builds_and_smokes_one_image() {
    let workflow = repo_text(CONTAINER);
    let jobs = container_job_ids(&workflow);
    assert_eq!(
        jobs,
        JOBS.to_vec(),
        "the container workflow must declare exactly {JOBS:?}: one rehearsal build, one publishing \
         build, its smoke and one promotion. A job that reappears beside them is a second image \
         published under the same tag series"
    );
}

/// #259 (S3): "The container smoke runs against an unpushed digest or a non-`latest` tag."
///
/// Each platform builds natively on its own runner (no QEMU emulation) and pushes strictly by
/// digest with no tag, so no release tag exists before both native smokes pass and parallel runners
/// never race on a shared tag.
#[test]
fn the_container_build_job_pushes_only_native_digests_without_release_tags() {
    let workflow = repo_text(CONTAINER);
    assert!(
        !workflow.contains("setup-qemu-action"),
        "the container workflow must build and smoke natively without `setup-qemu-action`"
    );

    let build = container_job(&workflow, BUILD);
    assert!(
        container_tag_rules(&build).is_empty(),
        "the build job must push zero tags (digests only): any release tag there is served before \
         both native smokes run"
    );
    assert!(
        build
            .iter()
            .any(|line| line.contains("push-by-digest=true,name-canonical=true,push=true")),
        "the build job must push strictly by digest with canonical names"
    );
    assert!(
        build.iter().any(|line| line.trim() == "load: false"),
        "the build job must not load the image locally: only the pushed digest is smoked"
    );
    assert!(
        build
            .iter()
            .any(|line| line.trim() == "name: oci-digest-${{ matrix.arch }}"),
        "the build job must upload each platform digest as `oci-digest-${{{{ matrix.arch }}}}`"
    );
    for expected in [
        "platform: linux/amd64",
        "runner: ubuntu-latest",
        "platform: linux/arm64",
        "runner: ubuntu-24.04-arm",
    ] {
        assert!(
            build.iter().any(|line| line.trim().contains(expected)),
            "the build matrix must include `{expected}` for native multi-arch builds"
        );
    }
}

/// #259 (S3) and T9 (S10): a release tag may only exist after both native smokes verify those exact
/// digests, and both tag series name the single assembled multi-arch manifest list.
#[test]
fn the_container_release_tags_are_promoted_only_after_the_smoke_passes() {
    let workflow = repo_text(CONTAINER);
    let declaring: Vec<String> = container_job_ids(&workflow)
        .into_iter()
        .filter(|id| {
            container_tag_rules(&container_job(&workflow, id.as_str()))
                .iter()
                .any(|rule| RELEASE_RULES.contains(&rule.as_str()))
        })
        .collect();
    assert_eq!(
        declaring,
        vec![RELEASE_TAG_JOB.to_string()],
        "exactly one job may declare any release tag rule, found {declaring:?}: a copy of a rule in a \
         second job pushes release tags from a job that never smoked"
    );

    let promote = container_job(&workflow, RELEASE_TAG_JOB);
    let needs = container_needs(&promote);
    for required in [BUILD, SMOKE] {
        assert!(
            needs.iter().any(|need| *need == required),
            "the job promoting the release tags must need `{required}`: without it the promotion runs \
             on an image that failed verification. needs = {needs:?}"
        );
    }
    assert!(
        promote.iter().any(|line| line.trim() == "pattern: oci-digest-*"),
        "the promotion must download all platform digests (`pattern: oci-digest-*`)"
    );
    let retag_step = container_step(&promote, "Retag the smoked digest into both tag series");
    for required in [
        "for arch in amd64 arm64; do",
        "amd64.digest",
        "arm64.digest",
        "docker buildx imagetools create \"${args[@]}\" \"$AMD64_SOURCE\" \"$ARM64_SOURCE\"",
    ] {
        assert!(
            retag_step.iter().any(|line| line.contains(required)),
            "the retag step must verify and assemble both native digests: missing `{required}`"
        );
    }
    assert!(
        !promote.iter().any(|line| line.contains("docker/build-push-action")),
        "the promotion must not build: a rebuild publishes bytes the smoke never ran"
    );
    assert!(
        !promote.iter().any(|line| line.trim() == "push: true"),
        "the promotion must not push a build: the smoked digests are already in the registry"
    );
}

/// The behaviour the native multi-arch migration must leave alone. Losing a trigger silently stops
/// publishing the image; losing a platform silently ships a single-arch image under a multi-arch tag.
#[test]
fn the_container_workflow_keeps_its_triggers_platforms_and_smoke_digests() {
    let workflow = repo_text(CONTAINER);
    let jobs_at = container_jobs_at(&workflow);
    let triggers: Vec<&str> = workflow[..jobs_at].lines().collect();
    assert!(
        triggers.contains(&"  release:") && triggers.contains(&"    types: [published]"),
        "the image must still publish on `release: published`"
    );
    assert!(
        triggers.contains(&"  workflow_dispatch:"),
        "the image must still be publishable by hand"
    );

    let build = container_job(&workflow, BUILD);
    assert!(
        build.iter().any(|line| line.trim() == "packages: write"),
        "the build job must still be allowed to push to the registry"
    );

    let smoke = container_job(&workflow, SMOKE);
    assert!(
        container_needs(&smoke).iter().any(|need| *need == BUILD),
        "the smoke must need its build, or it pulls a digest from another run"
    );
    for expected in [
        "platform: linux/amd64",
        "runner: ubuntu-latest",
        "platform: linux/arm64",
        "runner: ubuntu-24.04-arm",
        "name: oci-digest-${{ matrix.arch }}",
        "image=\"${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}@${digest}\"",
    ] {
        assert!(
            smoke.iter().any(|line| line.contains(expected)),
            "the smoke job must include `{expected}`: each architecture smokes its own native digest"
        );
    }
}

/// The gate, stripped back off a rule: the `enable=` value as a whole, the same condition spliced after
/// `latest`'s pre-existing guard, and the parentheses that splice required (`||` has to bind inside the
/// guard before `&&`, or `A || B && gate` would re-enable `latest` on a prerelease release event). Every
/// fragment is literal, so a rule that spells the condition differently is left untouched and fails the
/// comparison rather than being normalised away.
fn strip_prerelease_gate(rule: &str) -> String {
    rule.replace(",enable=${{ !github.event.release.prerelease }}", "")
        .replace("enable=${{ (", "enable=${{ ")
        .replace(") && !github.event.release.prerelease", "")
}

/// T7 / ADR-0005 / D3: "a prerelease publishes exactly its own version everywhere".
///
/// The workflow publishes on `release: published` with no prerelease filter, and it must keep doing so
/// — a prerelease image is wanted. The discrimination therefore lives in each rule's `enable=`
/// attribute, which `docker/metadata-action` evaluates per rule: a rule whose `enable` is false is not
/// emitted. `{{version}}` and `{{version}}-plugins` stay unconditional because those are the one tag
/// each series must carry.
///
/// Why `!github.event.release.prerelease` and not a release-event check: on `workflow_dispatch` and on
/// a `main` push there is no release payload, so `github.event.release` is absent, an absent property
/// evaluates to null, and null is falsy — `!null` is `true`. Both of those paths therefore evaluate the
/// gate as enabled and keep emitting the rules they emitted before T7; only a `release: published`
/// event with a prerelease tag disables them. The `latest` rule keeps its original
/// `(release event || main ref)` guard byte for byte and gains the gate after it, so `main` still
/// publishes `latest` and a stable release still publishes all four of its version tags.
#[test]
fn a_prerelease_publishes_its_own_version_and_no_partial_floating_or_commit_tag() {
    let workflow = repo_text(CONTAINER);
    let promote = container_job(&workflow, RELEASE_TAG_JOB);
    let rules = container_tag_rules(&container_step(&promote, RELEASE_TAG_STEP));
    let expected: Vec<String> = RELEASE_RULES.iter().map(|rule| rule.to_string()).collect();
    assert_eq!(
        rules, expected,
        "the promotion must declare exactly these tag rules, both series in one step: `{{{{version}}}}` \
         and `{{{{version}}}}-plugins` with no gate, so the prerelease exists under its own version, and \
         every other rule gated on the release's own flag, so no `{{{{major}}}}.{{{{minor}}}}`, \
         `{{{{major}}}}`, `latest`, `plugins` or `sha-<commit>` tag is published for a prerelease"
    );
}

/// The preserve half of T7: a stable release keeps every tag it emitted before the gate, byte for byte.
///
/// The gate is only an `enable=` condition, so removing it has to reproduce the pre-T7 rule list
/// exactly — same patterns, same order, same `latest` guard, same `sha` rule. A rule added, dropped or
/// reordered alongside the gate fails here even though the rule above would still see a gated list.
#[test]
fn a_stable_release_still_emits_the_tag_set_it_emitted_before_the_prerelease_gate() {
    let workflow = repo_text(CONTAINER);
    let promote = container_job(&workflow, RELEASE_TAG_JOB);
    let rules = container_tag_rules(&container_step(&promote, RELEASE_TAG_STEP));
    let stripped: Vec<String> = rules.iter().map(|rule| strip_prerelease_gate(rule)).collect();
    let before: Vec<String> = RELEASE_RULES_BEFORE_GATE.iter().map(|rule| rule.to_string()).collect();
    assert_eq!(
        stripped, before,
        "a stable release must emit exactly the tags it emitted before T7; stripping the prerelease \
         gate left {stripped:?}"
    );
}

#[test]
fn the_promoted_image_carries_slsa_build_provenance() {
    let workflow = repo_text(CONTAINER);
    let promote = container_job(&workflow, RELEASE_TAG_JOB);
    for permission in [
        "      id-token: write",
        "      attestations: write",
        "      artifact-metadata: write",
    ] {
        assert!(
            promote.contains(&permission),
            "the `{RELEASE_TAG_JOB}` job must declare `{}` so `actions/attest@v4` can mint and push \
             the SLSA provenance bundle for the promoted OCI image",
            permission.trim()
        );
    }
    let body = promote.join("\n");
    let retag_at = body
        .find("docker buildx imagetools create")
        .expect("the promotion must retag the smoked digests before attesting them");
    let inspect_at = body
        .find("docker buildx imagetools inspect")
        .expect("the promotion must resolve the pushed multi-arch manifest digest before attesting it");
    let attest_at = body
        .find("uses: actions/attest@v4")
        .expect("the promotion must attest SLSA build provenance with `actions/attest@v4`");
    assert!(
        retag_at < inspect_at && inspect_at < attest_at,
        "the SLSA provenance attestation must run after creating and inspecting the multi-arch manifest"
    );
    assert!(
        body.contains("echo \"digest=$manifest_digest\" >> \"$GITHUB_OUTPUT\""),
        "the promote step must export the resolved multi-arch manifest digest as `digest`"
    );
    for required in [
        "subject-name: ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}",
        "subject-digest: ${{ steps.promote.outputs.digest }}",
        "push-to-registry: true",
    ] {
        assert!(
            promote.iter().any(|line| line.trim() == required),
            "the OCI provenance step must set `{required}`"
        );
    }
}
