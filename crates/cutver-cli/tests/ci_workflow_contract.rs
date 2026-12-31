//! Contract tests binding the `main` ruleset to the workflows that produce its two required status
//! contexts: `CI gate` (`.github/workflows/ci.yml`) and `Exactly one type label`
//! (`.github/workflows/pr-labels.yml`).
//!
//! The ruleset lives outside the repository (id 27202161, enforcement `active`), so no test can
//! exercise it. Its single bypass actor is one `Integration`, the `cutver-release` app
//! (`actor_id 5200064`, mode `always`); the GitHub Actions integration cannot be one, because
//! GitHub rejects that with `422 ... must be part of the ruleset source or owner organization`.
//! What a test can hold is the edge every context name, trigger and `needs`/`env` wire depends on,
//! matched with the indentation the YAML actually has. `contains()` is deliberately not used: it
//! also passes on the wrong nesting level, on a comment, and on text appended to the end of the
//! file, which is how a text contract silently stops testing anything.
//!
//! Guards #257 (risk item 5: delivery/CI). Covers S1 (exact context), S2 (job-level `if: always()`),
//! S3 (`needs` covers every existing job), S4 (each leg wired to its own result), S5 (unfiltered
//! `pull_request` trigger), S6 (label job context + event set).

use std::path::PathBuf;

const CI: &str = ".github/workflows/ci.yml";
const LABELS: &str = ".github/workflows/pr-labels.yml";

/// The exact literal GitHub reports as the check context and the ruleset requires. Renaming either
/// side alone leaves the context permanently "Expected": every pull request unmergeable, nothing red.
const GATE_CONTEXT: &str = "CI gate";
const LABEL_CONTEXT: &str = "Exactly one type label";
/// Every leg whose result the umbrella job collapses.
const LEGS: [&str; 5] = ["changes", "docs", "test", "test-plugins", "publish-dry-run"];

fn repo_text(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .join(relative);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    raw.replace("\r\n", "\n") // line endings are a checkout setting
}

fn is_job_key(line: &str) -> bool {
    line.strip_prefix("  ")
        .is_some_and(|rest| !rest.starts_with(' ') && !rest.trim().is_empty())
}

/// Every job id declared under `jobs:`, in order.
fn job_ids(ci: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut in_jobs = false;
    for line in ci.lines() {
        if !in_jobs {
            in_jobs = line == "jobs:";
            continue;
        }
        if !is_job_key(line) {
            continue;
        }
        let rest = line.trim();
        if rest.starts_with('#') {
            continue;
        }
        if let Some(id) = rest.strip_suffix(':') {
            ids.push(id.to_string());
        }
    }
    ids
}

/// The lines of one job body: strictly between its key and the next job key.
///
/// Anchored to the `jobs:` section and to exact two-space indentation, so a same-named key
/// elsewhere (a step env var, a workflow section after `jobs:`) cannot stand in for the job.
fn job_lines<'a>(ci: &'a str, id: &str) -> Vec<&'a str> {
    let marker = "\njobs:\n";
    let jobs_at = ci
        .find(marker)
        .unwrap_or_else(|| panic!("{CI} must declare a `jobs:` section"))
        + marker.len();
    let body: Vec<&str> = ci[jobs_at..].lines().collect();
    let key = format!("  {id}:");
    let start = body
        .iter()
        .position(|line| *line == key)
        .unwrap_or_else(|| panic!("{CI} must declare the `{id}` job id"));
    let mut out = Vec::new();
    for line in &body[start + 1..] {
        if is_job_key(line) {
            break;
        }
        out.push(*line);
    }
    out
}

fn has_line(lines: &[&str], needle: &str) -> bool {
    lines.contains(&needle)
}

#[test]
fn the_gate_job_reports_the_exact_required_context() {
    let ci = repo_text(CI);
    let gate = job_lines(&ci, "gate");
    assert!(
        has_line(&gate, &format!("    name: {GATE_CONTEXT}")),
        "the `gate` job must declare exactly `    name: {GATE_CONTEXT}`: the ruleset requires that \
         literal context, so a suffix or a rename leaves every pull request waiting on a check that \
         never reports"
    );
    // Exactly one job may carry the required context, or which one satisfies the ruleset becomes a
    // function of evaluation order.
    let carriers: Vec<String> = job_ids(&ci)
        .into_iter()
        .filter(|id| has_line(&job_lines(&ci, id), &format!("    name: {GATE_CONTEXT}")))
        .collect();
    assert_eq!(
        carriers,
        vec!["gate".to_string()],
        "exactly the `gate` job may report `{GATE_CONTEXT}`"
    );
}

#[test]
fn the_gate_runs_unconditionally_and_covers_every_job() {
    let ci = repo_text(CI);
    let gate = job_lines(&ci, "gate");
    assert!(
        has_line(&gate, "    if: always()"),
        "`if: always()` must sit at job level (four spaces): on a step it cannot rescue the job, \
         which a failing need skips, and a skipped required check is neither green nor red"
    );
    assert!(
        has_line(&gate, &format!("    needs: [{}]", LEGS.join(", "))),
        "the gate must need exactly [{}] on one line",
        LEGS.join(", ")
    );

    // A leg added to `ci.yml` but left out of `needs` is silently unrequired: its failures run red
    // in the pull request and block nothing. Coverage is therefore checked against the jobs that
    // exist, not against a remembered list.
    let declared = job_ids(&ci);
    for leg in LEGS {
        assert!(
            declared.contains(&leg.to_string()),
            "the gate needs `{leg}`, which must be a real job id in {CI}"
        );
    }
    let ungated: Vec<&String> = declared
        .iter()
        .filter(|id| *id != "gate" && !LEGS.contains(&id.as_str()))
        .collect();
    assert!(
        ungated.is_empty(),
        "{CI} declares {ungated:?}, which the gate does not need: a failure there would not block a \
         merge. Add it to `needs` (and to LEGS) or delete it"
    );
}

#[test]
fn every_collapsed_leg_is_wired_to_its_own_result() {
    let ci = repo_text(CI);
    let gate = job_lines(&ci, "gate");

    // `          VAR: ${{ needs.<job>.result }}`
    let mut wires: Vec<(String, String)> = Vec::new();
    for line in &gate {
        let Some(rest) = line.strip_prefix("          ") else {
            continue;
        };
        let Some((var, value)) = rest.split_once(": ${{ needs.") else {
            continue;
        };
        let Some(job) = value.strip_suffix(".result }}") else {
            continue;
        };
        assert!(
            var.chars().all(|c| c.is_ascii_uppercase() || c == '_'),
            "unexpected env var `{var}`"
        );
        wires.push((var.to_string(), job.to_string()));
    }
    assert_eq!(
        wires.len(),
        LEGS.len(),
        "the gate must wire exactly {} need results into env vars, found {wires:?}",
        LEGS.len()
    );
    let mut wired_jobs: Vec<&str> = wires.iter().map(|(_, job)| job.as_str()).collect();
    wired_jobs.sort_unstable();
    let mut expected = LEGS.to_vec();
    expected.sort_unstable();
    assert_eq!(
        wired_jobs, expected,
        "each leg must be wired to its own env var: a copy-pasted `needs.<job>.result` leaves one \
         leg's failures unasserted while the gate still looks green"
    );

    // `test "$VAR" = success` for every wired var (at top level or inside the `else` branch of
    // `DOCS_ONLY`), and never the looser comparison.
    let mut asserted: Vec<&str> = gate
        .iter()
        .filter_map(|line| line.trim_start().strip_prefix("test \"$"))
        .filter_map(|rest| rest.strip_suffix("\" = success"))
        .collect();
    asserted.sort_unstable();
    let mut wired_vars: Vec<&str> = wires.iter().map(|(var, _)| var.as_str()).collect();
    wired_vars.sort_unstable();
    assert_eq!(
        asserted, wired_vars,
        "every wired result must be asserted with `= success`: a skipped or cancelled need also \
         reports non-success, so `!= failure` would pass it"
    );
    assert!(
        !gate.iter().any(|line| line.contains("!= failure")),
        "the gate must compare against `success`, never `!= failure`"
    );
}

#[test]
fn docs_only_fast_path_skips_heavy_legs_only_on_pull_requests() {
    let ci = repo_text(CI);
    let changes = job_lines(&ci, "changes");
    assert!(
        changes
            .iter()
            .any(|line| line.contains("if [ \"${{ github.event_name }}\" != \"pull_request\" ]; then")),
        "`changes` must fail closed when the event is not `pull_request` so `main` pushes and manual \
         dispatches always run the full matrix"
    );
    let docs = job_lines(&ci, "docs");
    assert!(
        has_line(&docs, "    needs: [changes]"),
        "`docs` must depend on `changes`"
    );
    assert!(
        !docs.iter().any(|line| line.starts_with("    if:")),
        "`docs` must never be skipped at job level"
    );
    for heavy in ["test", "test-plugins", "publish-dry-run"] {
        let job = job_lines(&ci, heavy);
        assert!(
            has_line(&job, "    needs: [changes]"),
            "`{heavy}` must depend on `changes` to receive `docs_only`"
        );
        assert!(
            has_line(&job, "    if: needs.changes.outputs.docs_only != 'true'"),
            "`{heavy}` must skip only when `docs_only == 'true'`"
        );
    }
    let gate = job_lines(&ci, "gate");
    assert!(
        has_line(&gate, "          if [ \"$DOCS_ONLY\" = true ]; then"),
        "`gate` must branch explicitly on `DOCS_ONLY = true`"
    );
    for var in ["TEST", "TEST_PLUGINS", "PUBLISH_DRY_RUN"] {
        assert!(
            has_line(&gate, &format!("            test \"${var}\" = skipped")),
            "`gate` must assert `{var}` is `skipped` on docs-only pull requests"
        );
    }
}

#[test]
fn the_publish_dry_run_verifies_the_whole_workspace_without_skipping_builds() {
    let ci = repo_text(CI);
    let publish = job_lines(&ci, "publish-dry-run");
    assert!(
        has_line(&publish, "      - run: cargo publish --workspace --dry-run --locked"),
        "`publish-dry-run` must run `      - run: cargo publish --workspace --dry-run --locked` so an \
         engine surface bump verifies the packaged CLI against the workspace engine before publication (#501)"
    );
    assert!(
        !publish
            .iter()
            .any(|line| !line.trim_start().starts_with('#') && line.contains("--no-verify")),
        "`publish-dry-run` must not pass `--no-verify`: skipping verification replaces a real compile proof \
         with a promise (#501)"
    );
}

#[test]
fn the_pr_trigger_produces_checks_for_every_pull_request() {
    let ci = repo_text(CI);
    let jobs_at = ci.find("\njobs:\n").expect("jobs section");
    let triggers = &ci[..jobs_at];
    assert!(
        has_line(&triggers.lines().collect::<Vec<_>>(), "  pull_request:"),
        "{CI} must run on `pull_request:`: a required context only exists where its workflow runs"
    );
    // `  pull_request:` must stay bare. A `paths`, `paths-ignore` or `branches` filter under it
    // means pull requests that touch nothing in the filter produce no check at all, and the ruleset
    // waits on a context that will never arrive.
    let mut after_pr = false;
    for line in triggers.lines() {
        if line == "  pull_request:" {
            after_pr = true;
            continue;
        }
        if after_pr && is_job_key(line) {
            after_pr = false;
        }
        if !after_pr || !line.starts_with("    ") || line.trim_start().starts_with('#') {
            continue;
        }
        let key = line.trim();
        for filter in ["paths:", "paths-ignore:", "branches:", "branches-ignore:", "types:"] {
            assert!(
                !key.starts_with(filter),
                "`pull_request` must stay unfiltered: `{filter}` under it means some pull requests \
                 never report `{GATE_CONTEXT}` and can never merge"
            );
        }
    }
}

#[test]
fn the_label_check_reports_the_exact_required_context_on_a_fresh_pull_request() {
    let labels = repo_text(LABELS);
    let job = job_lines(&labels, "type-label");
    assert!(
        has_line(&job, &format!("    name: {LABEL_CONTEXT}")),
        "the label job must declare exactly `    name: {LABEL_CONTEXT}`: the ruleset requires that \
         literal context"
    );

    let types = labels
        .lines()
        .find(|line| line.trim_start().starts_with("types:"))
        .unwrap_or_else(|| panic!("{LABELS} must declare the pull_request types it answers"));
    let inner = types
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(inner, _)| inner)
        .unwrap_or_else(|| panic!("{LABELS} types must be an inline list, found: {types}"));
    let mut events: Vec<&str> = inner.split(',').map(str::trim).filter(|e| !e.is_empty()).collect();
    events.sort_unstable();
    // `opened` is what keeps a required check out of "Expected" on a fresh pull request, and it
    // carries labels applied in the same `gh pr create`. The others re-answer when it can change.
    assert_eq!(
        events,
        vec!["labeled", "opened", "reopened", "synchronize", "unlabeled"],
        "{LABELS} must answer exactly these events; changing them changes which pull requests ever \
         report `{LABEL_CONTEXT}`. Update this list and the ruleset together"
    );
}

/// The ceiling's scope, named once. `CONTRIBUTING.md` sat outside it on honour until the contract's own
/// re-evaluation found the hole: the page documenting the ceiling was the one document the walk could
/// not see.
const GOVERNED_ROOT_FILES: [&str; 2] = ["README.md", "CONTRIBUTING.md"];

/// Documents inside the ceiling's scope that are exempt by name, each with the reason the exemption is
/// allowed. A reference page is scanned for one clause at a time rather than read whole, so the 3-5
/// minute attention argument that sets the ceiling does not reach it. Writing the exemption down is the
/// point: an implied exemption is exactly how `CONTRIBUTING.md` escaped the walk.
const EXEMPT: [(&str, &str); 1] = [(
    "CONTRACT.md",
    "defines the ceiling and is consulted clause by clause rather than read whole \
     (CONTRACT.md, Pillar IV.5)",
)];

/// `ci.yml` enforces the documentation line ceiling as a shell loop inside the `docs` job, where this
/// file cannot see it as a step, so an over-long document failed only in CI — three times in one day.
/// This mirrors that loop locally: same ceiling, same file set, no network and no workflow step.
#[test]
fn every_document_stays_under_the_line_ceiling() {
    const CEILING: usize = 200;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root");
    let mut files: Vec<std::path::PathBuf> = GOVERNED_ROOT_FILES.iter().map(|name| root.join(name)).collect();
    collect_markdown(&root.join("docs"), &mut files);

    let mut over = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a documentation file must be readable");
        let lines = text.lines().count();
        if lines > CEILING {
            let name = file.strip_prefix(root).unwrap_or(&file).display().to_string();
            over.push(format!("{name} has {lines}"));
        }
    }
    assert!(
        over.is_empty(),
        "the ceiling is {CEILING} lines (CONTRACT.md, Pillar IV.5); these are over it: {over:?}"
    );
}

/// An exemption is a claim about a real file. Without this, deleting or renaming the exempt document
/// leaves a named exemption protecting nothing, and an entry with no reason passes review unnoticed.
#[test]
fn every_named_exemption_is_real_and_carries_its_reason() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root");
    for (name, reason) in EXEMPT {
        assert!(
            !reason.trim().is_empty(),
            "{name} is exempt from the line ceiling with no written reason; an exemption nobody had to \
             justify is how CONTRIBUTING.md stayed outside the walk"
        );
        assert!(
            root.join(name).is_file(),
            "{name} is exempt from the line ceiling but does not exist; delete the exemption"
        );
        assert!(
            !GOVERNED_ROOT_FILES.contains(&name) && !name.starts_with("docs/"),
            "{name} is both exempt and governed by the walk; one of the two is a lie"
        );
    }
}

/// The loop in `ci.yml` and [`GOVERNED_ROOT_FILES`] are two copies of one decision. When they drift,
/// the passing suite and the blocking pipeline disagree about the same file set, and only the pipeline
/// copy stops the merge.
#[test]
fn the_ci_loop_governs_the_same_root_files_as_this_test() {
    let ci = repo_text(CI);
    let loop_line = ci
        .lines()
        .find(|line| line.contains("for file in ") && line.contains("find docs"))
        .expect("ci.yml must keep a documentation line-budget loop that walks docs");
    for name in GOVERNED_ROOT_FILES {
        assert!(
            loop_line.contains(name),
            "ci.yml's line-budget loop does not govern {name}; it reads {loop_line:?}"
        );
    }
    for (name, _) in EXEMPT {
        assert!(
            !loop_line.contains(name),
            "ci.yml's line-budget loop governs the exempt {name}; the two copies disagree"
        );
    }
}

fn collect_markdown(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_markdown(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
}
