//! Contract tests binding `cutver.toml` to `.github/workflows/release.yml`, the workflow that cuts
//! a release: the crate version, the git tag and the draft release.
//!
//! The release workflow cannot be run from a test, but every coupling that would silently break a
//! release is text-visible. Each assertion names the release failure it prevents, so a future edit
//! to either file fails here instead of during a dispatch.
//!
//! The OCI half of the same release is pinned in `container_workflow_contract.rs`.
//!
//! Guards PR #229 (risk item 5: delivery/CI).

use std::path::PathBuf;

use cutver::config;
use cutver::plugin::types::{Capability, RuntimeKind};
use cutver::plugin::{PluginConfig, PluginName};

const PLUGIN: &str = "github-publish";
/// Every job id in the file, in declaration order.
const JOBS: [&str; 5] = ["version", "build-plugins", "smoke-plugins", "attest", "publish"];
/// The jobs whose green result the publish job waits on: the bump, the plugin build, its smoke and
/// the job that records that smoke as a gate attestation.
const VERIFIED_BEFORE_PUBLISHING: [&str; 4] = ["version", "build-plugins", "smoke-plugins", "attest"];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn repo_text(relative: &str) -> String {
    let path = repo_root().join(relative);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    // Git checks these files out with CRLF on Windows. Line endings are a checkout setting, not
    // content, so every assertion in this file compares normalised text.
    raw.replace("\r\n", "\n")
}

/// One job body, anchored on its two-space job key so a same-named value elsewhere in the file (a
/// `needs:` entry, a step name, an output) cannot stand in for the job. The last job runs to EOF.
fn job<'a>(workflow: &'a str, id: &str) -> &'a str {
    let marker = format!("\n  {id}:\n");
    let start = workflow
        .find(&marker)
        .unwrap_or_else(|| panic!("release.yml must declare the `{id}` job"))
        + marker.len();
    let rest = &workflow[start..];
    let end = JOBS
        .iter()
        .filter_map(|next| rest.find(&format!("\n  {next}:\n")))
        .min()
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The lines of a workflow fragment that are not comments.
///
/// A comment can name a command — the version job's preamble explains why the bump step defers and
/// says `cutver release bump` while doing it — so a pin has to read what the runner executes, not the prose
/// around it.
fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The one step of a job body whose code contains `marker`, split on the six-space step marker.
///
/// Binding an `id:` to the step that runs a command needs the step's own text: `job()` returns the
/// whole body, where `id: cutver` could sit on any step and still satisfy a `contains`.
fn step_containing<'a>(job_body: &'a str, marker: &str) -> &'a str {
    let starts: Vec<usize> = job_body
        .match_indices("\n      - ")
        .map(|(index, _)| index + 1)
        .collect();
    assert!(!starts.is_empty(), "the job body declares no step");
    for (position, start) in starts.iter().enumerate() {
        let end = starts.get(position + 1).copied().unwrap_or(job_body.len());
        let block = &job_body[*start..end];
        if code(block).contains(marker) {
            return block;
        }
    }
    panic!("no step in this job body runs `{marker}`")
}

/// The `key: value` pairs a job declares under its top-level `outputs:` map, comments dropped.
///
/// Reading the map as pairs is what separates an output that is sourced from a step from one that
/// is a constant: a `contains` on the whole job body cannot tell `steps.cutver.outputs.version` from
/// `steps.release.outputs.version`, and both render a string that looks like an output name.
fn declared_outputs(job_body: &str) -> Vec<(String, String)> {
    const MARKER: &str = "\n    outputs:\n";
    let start = job_body
        .find(MARKER)
        .unwrap_or_else(|| panic!("the job must declare its outputs under `outputs:`"))
        + MARKER.len();
    let mut outputs = Vec::new();
    for line in job_body[start..].lines() {
        let Some(line) = line.strip_prefix("      ") else {
            break;
        };
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .unwrap_or_else(|| panic!("an output must be declared as `key: value`, got `{line}`"));
        outputs.push((key.trim().to_string(), value.trim().to_string()));
    }
    assert!(
        !outputs.is_empty(),
        "the version job must declare the outputs its dependants read"
    );
    outputs
}

/// The `else` and `fi` that belong to the line containing `exists`, as indices into its lines.
///
/// "The next `fi`" is the wrong question once the branch holds an `if` of its own: the block that
/// closes the test is the one at the same indentation, which is also how the shell reads it.
fn branch_of(text: &str, exists: &str) -> (usize, usize, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let at = lines
        .iter()
        .position(|line| line.contains(exists))
        .unwrap_or_else(|| panic!("no line contains `{exists}`: {text}"));
    let column = indent(lines[at]);
    let else_at = (at..lines.len())
        .find(|index| lines[*index].trim() == "else" && indent(lines[*index]) == column)
        .unwrap_or_else(|| panic!("`{exists}` must have an `else` branch at its own indentation: {text}"));
    let fi_at = (else_at..lines.len())
        .find(|index| lines[*index].trim() == "fi" && indent(lines[*index]) == column)
        .unwrap_or_else(|| panic!("the `else` of `{exists}` must close with its own `fi`: {text}"));
    (at, else_at, fi_at)
}

/// One `workflow_dispatch` input, as declared: its block under `inputs:`, comments dropped.
///
/// Reading the block — not the whole file — is what separates an input that exists from a string
/// that happens to appear somewhere in the workflow: an `options:` list under another input or a
/// `default:` inside an unrelated job would satisfy a `contains` on `release.yml`.
fn dispatch_input(workflow: &str, name: &str) -> String {
    const INPUTS: &str = "\n    inputs:\n";
    let dispatch = workflow
        .find("\n  workflow_dispatch:\n")
        .expect("release.yml must be dispatchable by hand");
    let start = dispatch
        + workflow[dispatch..]
            .find(INPUTS)
            .unwrap_or_else(|| panic!("the dispatch must declare its inputs under `inputs:`"))
        + INPUTS.len();
    let marker = format!("\n      {name}:\n");
    let at = workflow[start..]
        .find(&marker)
        .unwrap_or_else(|| panic!("the dispatch must declare a `{name}` input"))
        + start
        + marker.len();

    let block = &workflow[at..];
    // An input's keys sit at six spaces and their children at eight, so the first non-blank line
    // indented by six or less is either the next input or the end of the map.
    let end = block
        .match_indices('\n')
        .find(|(index, _)| {
            let line = &block[index + 1..];
            !line.trim().is_empty() && line.len() - line.trim_start_matches(' ').len() <= 6
        })
        .map(|(index, _)| index)
        .unwrap_or(block.len());
    code(&block[..end])
}

/// The shell a step runs, read from its own `run: |` block rather than from the whole step: the
/// `env:` keys below it and the step's YAML header are not shell, and a reader that took them for
/// shell would have to guess what they add to the command line.
fn run_script(step: &str) -> String {
    const MARKER: &str = "        run: |\n";
    let start = step
        .find(MARKER)
        .unwrap_or_else(|| panic!("the step must carry a `run: |` block: {step}"))
        + MARKER.len();
    let body: Vec<&str> = step[start..]
        .lines()
        .take_while(|line| line.trim().is_empty() || line.starts_with("          "))
        .collect();
    code(&body.join("\n"))
}

/// The value one `${{ inputs.<name> }}` reference takes for the dispatch a test asks about.
///
/// The bump step reads three inputs and nothing else, so the reader models exactly that shape and
/// fails on anything new instead of guessing: a construct it skipped would be an argv nobody
/// checked, which is the same as no test at all.
fn expression(expr: &str, dispatch: &[(&str, &str)]) -> String {
    let reference = expr
        .trim()
        .strip_prefix("inputs.")
        .unwrap_or_else(|| panic!("the bump step reads `${{{{ {expr} }}}}`, which this reader does not model"));
    let (name, fallback) = match reference.split_once("||") {
        Some((name, fallback)) => (name.trim(), Some(fallback.trim().trim_matches('\''))),
        None => (reference.trim(), None),
    };
    let value = dispatch
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
        .unwrap_or_else(|| panic!("this dispatch sets no `{name}`, whose value decides the argv"));
    let value = if value.is_empty() {
        fallback.unwrap_or("")
    } else {
        value
    };
    assert!(
        !value.contains(char::is_whitespace),
        "a dispatch value with whitespace in it cannot be modelled here: `{name}` is `{value}`"
    );
    value.to_string()
}

/// `text` with every `${{ … }}` replaced by the value this dispatch gives it.
fn expand(text: &str, dispatch: &[(&str, &str)]) -> String {
    let mut expanded = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("${{") {
        expanded.push_str(&rest[..at]);
        let close = rest[at..]
            .find("}}")
            .unwrap_or_else(|| panic!("unterminated `${{{{` in `{text}`"))
            + at;
        expanded.push_str(&expression(&rest[at + 3..close], dispatch));
        rest = &rest[close + 2..];
    }
    expanded.push_str(rest);
    expanded
}

/// The words of one shell array literal after expansion, quotes stripped: `--channel "alpha"` is two
/// arguments, and `""` is the one empty argument an unset input would contribute if it were passed.
fn shell_words(contents: &str, dispatch: &[(&str, &str)]) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for character in expand(contents, dispatch).chars() {
        match character {
            '"' => quoted = !quoted,
            ' ' | '\t' if !quoted => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
            other => current.push(other),
        }
    }
    assert!(
        !quoted,
        "unbalanced quote in `{contents}`: the reader cannot split it into arguments"
    );
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Whether one shell test passes for this dispatch: `-n` on a value, and `=` against a literal.
fn holds(test: &str, dispatch: &[(&str, &str)]) -> bool {
    if let Some(reference) = test.strip_prefix("[ -n ").and_then(|rest| rest.strip_suffix(" ]")) {
        let words = shell_words(reference, dispatch);
        return words.len() == 1 && !words[0].is_empty();
    }
    if let Some(rest) = test.strip_prefix("[ ").and_then(|rest| rest.strip_suffix(" ]"))
        && let Some((reference, expected)) = rest.split_once(" = ")
    {
        let words = shell_words(reference, dispatch);
        return words.len() == 1 && words[0] == expected.trim().trim_matches('"');
    }
    panic!("the bump step tests `{test}`, a condition this reader does not model")
}

/// The two promotion commands, one per channel, exactly as the pipeline runs them.
///
/// Written out in full rather than assembled from flags: the two lines ask for opposite states, and
/// a `--prerelease` that landed in the stable arm, or a `--latest=true` in the prerelease one, would
/// still satisfy any substring check on the step.
const PROMOTE_STABLE: &str = "gh release edit \"$TAG\" --draft=false --prerelease=false --latest=true";
const PROMOTE_PRERELEASE: &str = "gh release edit \"$TAG\" --draft=false --prerelease --latest=false";

/// The `cutver release bump` invocation exactly as the pipeline runs it today.
///
/// Byte-identical is the requirement for a dispatch that sets no channel: the channel is appended to
/// the argument array, so this line never learns about it and an untouched dispatch cannot change.
const BUMP_CALL: &str = "cutver release bump \"${{ inputs.bump || 'auto' }}\" \"${args[@]}\"";

/// The argv the bump step produces for one dispatch, read from the shell it runs.
///
/// The channel flag only means anything if it reaches this command line, and `contains("--channel")`
/// cannot tell a guarded append from one spliced into the call: the flag printed unconditionally, or
/// appended after the call, reads the same to a substring check while `release.yml` runs a different
/// command. So the array is built here the way the shell builds it, from the step's own lines, and any
/// construct this reader does not model stops the test rather than being skipped.
fn bump_arguments(step: &str, dispatch: &[(&str, &str)]) -> Vec<String> {
    let script = run_script(step);
    let call_at = script
        .find("cutver release bump \"")
        .unwrap_or_else(|| panic!("the version job must run `cutver release bump`: {script}"));
    let (head, rest) = script.split_at(call_at);
    let call = rest.lines().next().unwrap_or_default();
    assert_eq!(
        call, BUMP_CALL,
        "the bump invocation must stay byte-identical: the channel is appended to `args`, never \
         spliced into the call line, or a dispatch that sets no channel stops running today's argv"
    );

    // The noun and the verb `BUMP_CALL` opens with, then the level: the argv the shell hands the
    // binary, which is what a CLI named under a noun has to receive.
    let mut arguments = vec![
        "release".to_string(),
        "bump".to_string(),
        expand("${{ inputs.bump || 'auto' }}", dispatch),
    ];
    // `None` while no branch is open, `Some(false)` while skipping the branch that did not apply.
    let mut branch: Option<bool> = None;
    for line in head.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(test) = line.strip_prefix("if ").and_then(|rest| rest.strip_suffix("; then")) {
            assert!(
                branch.is_none(),
                "the reader models one conditional at a time, and the bump step nests `{line}`"
            );
            branch = Some(holds(test, dispatch));
            continue;
        }
        if line == "fi" {
            assert!(branch.take().is_some(), "`fi` without an `if` in the bump step: {head}");
            continue;
        }
        if branch == Some(false) {
            continue;
        }
        if let Some(contents) = line
            .strip_prefix("args=(")
            .or_else(|| line.strip_prefix("args+=("))
            .and_then(|rest| rest.strip_suffix(')'))
        {
            arguments.extend(shell_words(contents, dispatch));
            continue;
        }
        panic!(
            "the bump step runs `{line}`, a construct this reader does not model: extend it with the \
             arguments that line adds, or the argv this test reads is not the one the step builds"
        );
    }
    assert!(
        branch.is_none(),
        "the bump step leaves a conditional open before its call: {head}"
    );
    arguments
}

/// D4: a prerelease publishes the crate too, on the same run that publishes everything else.
///
/// The cost is permanent — a crates.io version can be yanked and never deleted — and the maintainer
/// accepted it, because the crate is the surface under test and `cargo publish` is where
/// `publish --resume`'s `publish-<n>` attestation lives. Gating this entry on `stable` would not
/// protect the registry; it would silently reverse the decision and leave that path unexercised on
/// exactly the channel the ladder exists to prove.
#[test]
fn the_publish_commands_publish_the_crate_on_every_channel() {
    let config_path = repo_root().join("cutver.toml");
    let cfg = config::load(config_path).expect("the repository cutver.toml must load");
    assert!(
        cfg.publish
            .commands
            .iter()
            .any(|command| command.trim() == "cargo publish -p cutver"),
        "`[publish].commands` must publish the crate on every channel, prereleases included (D4, \
         ADR-0005): the ladder proves the registry path, and a stable gate here is a decision to \
         revisit out loud rather than in a diff"
    );
}

fn declared_plugin() -> PluginConfig {
    let config_path = repo_root().join("cutver.toml");
    let cfg = config::load(config_path).expect("the repository cutver.toml must load");
    let name = PluginName::new(PLUGIN).unwrap();
    cfg.plugins
        .get(&name)
        .cloned()
        .unwrap_or_else(|| panic!("cutver.toml must declare [plugins.{PLUGIN}]"))
}

/// The workflow must not repeat what `cutver.toml` already declares. A second copy of the
/// artifact name drifted the moment the pin moved, and the release then looked for a file nobody
/// wrote. `cutver plugin restore` reads `source` and `hash` from the configuration, writes into
/// the cache root the host resolves, and verifies the digest as it downloads.
#[test]
fn workflow_restores_the_declared_plugins_instead_of_pinning_them_again() {
    let workflow = repo_text(".github/workflows/release.yml");
    assert!(
        workflow.contains("cutver plugin restore"),
        "release.yml must hydrate the plugin cache with `cutver plugin restore`"
    );
    assert!(
        !workflow.contains(&format!("{PLUGIN}-v")),
        "release.yml must not name a plugin version of its own: cutver.toml owns the pin"
    );
}

/// The release must be cut by the CLI built from the commit being released.
///
/// `cutver/setup` resolves `version: latest`, i.e. the previously published binary, so a defect in
/// the sandbox or in the release path could only ship in a release it was unable to cut. #251 did
/// exactly that: 0.17.0 could not read `cutver.toml` inside the plugin sandbox, `github-publish`
/// 0.2.x failed closed, and 0.18.0 was blocked until the pin was rolled back to 0.1.2 by hand.
/// These assertions fail if the workflow goes back to depending on an external binary.
#[test]
fn the_release_is_cut_by_the_cli_built_from_the_released_commit() {
    let workflow = repo_text(".github/workflows/release.yml");
    assert!(
        !workflow.contains("uses: cutver/release@v1"),
        "the release must not run the published action: `cutver/release` resolves `version: latest`, \
         so a fix in the release path could only ship in a release it was unable to cut"
    );

    // Scoped to the job that cuts the release: a literal elsewhere in the file keeps the test green
    // while the mechanism is dead.
    let version = job(&workflow, "version");
    let built = version.find("Build the CLI from this commit").expect("build step");
    let on_path = version.find("Put the built CLI first on PATH").expect("PATH step");
    let restored = version.find("run: cutver plugin restore").expect("plugin restore step");
    let bump = version
        .find("cutver release bump \"${{ inputs.bump || 'auto' }}\"")
        .expect("bump step");
    assert!(
        built < on_path && on_path < restored && restored < bump,
        "the plugin-enabled CLI must be built, put on PATH and hydrated with the declared plugins \
         before the bump step runs: every step in between shells out to whatever `cutver` resolves"
    );
    // Later jobs may install a published CLI on purpose: the smoke test proves the artifact a user
    // downloads works. What must never happen is an installed binary *cutting* the release.
    assert!(
        !version[..bump].contains("uses: cutver/setup"),
        "no published CLI may be installed before the release step: the binary that cuts release N must be N's code"
    );
}

/// The plugin only owns the release if it is a draft: its `draft` field defaults to false, and a
/// non-draft release is published the moment `on_post_release` fires, before its assets exist.
#[test]
fn plugin_creates_the_release_as_a_draft() {
    let plugin = declared_plugin();
    let plugin_config = plugin.config.expect("the publish plugin needs a config table");
    assert_eq!(
        plugin_config.get("draft").and_then(|value| value.as_bool()),
        Some(true),
        "`draft = true` is required: the default publishes a public, asset-less release before build"
    );
    assert!(
        plugin_config
            .get("repository")
            .and_then(|value| value.as_str())
            .is_some(),
        "the plugin needs `config.repository` to address the API"
    );
}

/// S6: `[plugins.github-publish.config]` must not declare `prerelease`.
///
/// GitHub's own rule is the protection: "The latest release is the most recent non-prerelease,
/// non-draft release" and "Drafts and prereleases cannot be set as latest". The plugin leans on it by
/// deriving the mark from the version it is handed
/// (`plugins/github-publish/src/post_release.rs:78-80`, `config.prerelease.unwrap_or_else(||
/// is_prerelease(&payload.version))`), so this key is the one thing that cancels the derivation while
/// the repository never has to set anything. Unset is not "false": unset is "let the version decide".
/// `prerelease = false` would make the draft for `0.22.0-alpha.1` a non-prerelease release, and a
/// non-prerelease release is exactly what can take the repository's Latest slot — the slot
/// `uses: cutver/setup@v0` resolves with its `version: latest` default. `prerelease = true` would go
/// the other way and mark every stable release as a prerelease, which no `--latest=true` can undo.
#[test]
fn the_publish_plugin_config_declares_no_prerelease_key() {
    let plugin = declared_plugin();
    let plugin_config = plugin.config.expect("the publish plugin needs a config table");
    assert!(
        !plugin_config.contains_key("prerelease"),
        "`[plugins.github-publish.config]` must not declare `prerelease`: leaving it unset is what \
         makes the plugin derive the mark from the released version, so `0.22.0-alpha.1` is created \
         as a prerelease. Setting it false would let an alpha take the repository's Latest slot, \
         because only a release *marked* prerelease is protected from it, and `version: latest` is \
         what `uses: cutver/setup@v0` installs by default"
    );
}

/// Events are compared by exact string, and lifecycle events only reach `lifecycle.v1` plugins.
#[test]
fn declared_capability_events_and_permissions_are_the_ones_the_host_uses() {
    let plugin = declared_plugin();
    assert_eq!(plugin.runtime, RuntimeKind::Wasm);
    assert!(plugin.capabilities.contains(&Capability::LifecycleV1));
    assert_eq!(
        plugin.events,
        vec!["on_pre_bump".to_string(), "on_post_release".to_string()]
    );
    for key in ["GITHUB_TOKEN", "GITHUB_REPOSITORY"] {
        assert!(
            plugin.permissions.env.iter().any(|declared| declared == key),
            "`{key}` must be declared in permissions.env to reach the guest"
        );
    }
    assert!(plugin.permissions.network.iter().any(|host| host == "api.github.com"));
}

/// A lean binary cannot create the wasm driver, and a boolean input only forwards if it is wired.
#[test]
fn workflow_requests_the_plugin_build_and_forwards_dry_run() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    assert!(
        version.contains("cargo build --locked --release -p cutver --features plugins"),
        "the version job must build the plugin-enabled CLI: a lean build fails closed on the \
         [plugins.github-publish] declaration"
    );
    assert!(
        version.contains("if [ \"${{ inputs.dry_run }}\" = \"true\" ]"),
        "the `workflow_dispatch` boolean must drive the flag, or `dry_run: true` still releases"
    );
    assert!(
        version.contains("args+=(--dry-run)"),
        "`--dry-run` must be the branch `inputs.dry_run` controls"
    );
    for key in ["GITHUB_TOKEN:", "GITHUB_REPOSITORY:"] {
        assert!(
            version.contains(key),
            "the bump step must export `{key}`, or the declared permission arrives empty"
        );
    }
}

/// S1: the channel is the dispatch's own closed choice, and its empty default is load-bearing.
///
/// The option set is `cutver release bump --channel`'s ladder and nothing else: a free-text input accepts
/// `alhpa`, and the bump then fails after the token mint, the checkout and the release-profile build
/// instead of at the dispatch form. The empty option is what keeps a dispatch that never heard of the
/// ladder on today's argv, so it has to be the default rather than the first channel in the list.
#[test]
fn the_dispatch_declares_the_channel_as_a_choice_input() {
    let workflow = repo_text(".github/workflows/release.yml");
    let input = dispatch_input(&workflow, "channel");

    assert!(
        input.contains("        type: choice"),
        "the `channel` input must be a `choice`, so the dispatch form can only submit a channel the \
         ladder knows: {input}"
    );
    assert!(
        input.contains("        required: false"),
        "the `channel` input must stay optional: a dispatch without it is the stable release this \
         workflow already cuts: {input}"
    );
    assert!(
        input.contains("        default: \"\""),
        "the `channel` input must default to empty: any other default silently turns every existing \
         dispatch into a prerelease, and `inputs.channel` would never be empty for the guard to \
         skip: {input}"
    );
    let options: Vec<&str> = input
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix("- "))
        .collect();
    assert_eq!(
        options,
        ["\"\"", "alpha", "beta", "rc", "stable"],
        "the `channel` options must be the empty choice followed by the ladder `cutver release bump --channel` \
         accepts, in that order: a free-text or differently-spelled option set fails at the bump, \
         after the build, instead of at the dispatch form: {input}"
    );
}

/// #259: the version job must leave no trace a failed smoke would have to undo. A tag cannot be
/// unpublished, a crate version cannot be reused, and a public release without its assets is
/// exactly what `draft = true` exists to prevent.
#[test]
fn the_version_job_publishes_nothing_irreversible() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let version_code = code(version);
    let bump_step = step_containing(version, "cutver release bump");
    let bump_code = code(bump_step);
    // Both spellings of the closing verb: the deprecated one is still reachable through the 2.0.0
    // shim (ADR-0008 rule 3), so a version job that regressed to it would still publish here.
    for forbidden in ["cutver release publish", "cutver publish", "cargo publish", "git tag"] {
        assert!(
            !version_code.contains(forbidden),
            "the version job must not run `{forbidden}`: an irreversible step there means a run whose \
             smoke fails has already published a tag, a crate version or a public release"
        );
    }
    assert!(
        bump_code.contains("--defer-publish"),
        "the bump step must pass `--defer-publish`, or `cutver release bump` runs the tag, the registry and \
         `on_post_release` inside the version job again"
    );
    assert!(
        version_code.contains("id: cutver"),
        "the job outputs must come from a step that carries `id: cutver`, which is what \
         `steps.cutver.outputs.*` reads"
    );
    // Phase 4B of #326: the bump step owns the job outputs. `cutver release bump` writes them to
    // `$GITHUB_OUTPUT` itself, so a `--report` or a `jq` back in this job is not a style regression:
    // it is a second authority over the release result, and two authorities drift.
    assert!(
        bump_code.contains("id: cutver"),
        "the job outputs read `steps.cutver.outputs.*`, so the step that runs `cutver release bump` must \
         carry `id: cutver` — and it must be that step, not a second one that parses its output"
    );
    assert!(
        !version_code.contains("--report"),
        "no step in the version job may pass `--report`: the report file is a local and script \
         surface, and the workflow reads the tool's step outputs instead — a step that writes it and \
         another that reads it back is a second authority over the release result next to the tool"
    );
    assert!(
        !version_code.contains(".cutver-release.json"),
        "no step in the version job may name `.cutver-release.json`: reading the report back — with \
         `jq`, `python3` or any other tool — makes the workflow parse the release result instead of \
         reading the step outputs the bump step wrote"
    );
    assert!(
        !workflow.contains(".cutver-release.json"),
        "release.yml must not name `.cutver-release.json` anywhere: the release result has one owner, \
         the bump step's outputs, and a reader anywhere in the file is the coupling phase 4B removed"
    );
    assert!(
        !version_code.contains("jq"),
        "the version job must not parse a release report with `jq`: `cutver release bump` writes the outputs \
         the downstream jobs read, so a parser here would silently go stale"
    );
}

/// S2: the bump step fails closed when the tool wrote no usable release status.
///
/// The report-file existence check was the old guard against a run that published nothing and left
/// every downstream job skipped. Its replacement must accept exactly the two values the gated `if:`
/// conditions compare against: presence alone is not enough, because a `released=` line with an
/// empty value renders `steps.cutver.outputs.released` empty and skips the same jobs on the same
/// green run.
#[test]
fn the_bump_step_fails_closed_when_the_tool_wrote_no_outputs() {
    const GUARD: &str = "grep -qE '^released=(true|false)$' \"$GITHUB_OUTPUT\"";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let bump_code = code(step_containing(version, "cutver release bump"));

    let call_at = bump_code
        .find("cutver release bump \"")
        .expect("the version job must run `cutver release bump`");
    let guard_at = bump_code.find(GUARD).unwrap_or_else(|| {
        panic!(
            "the bump step must read exactly `released=true` or `released=false` from \
             $GITHUB_OUTPUT: a presence-only match lets an empty value through, and every job gated \
             on `released == 'true'` is then skipped on a green run: {bump_code}"
        )
    });
    assert!(
        call_at < guard_at,
        "the guard must read $GITHUB_OUTPUT after `cutver release bump` wrote it: checked before the call it \
         reads a stale or absent file and fails a healthy release: {bump_code}"
    );
    assert!(
        bump_code.contains("exit 1"),
        "the guard must fail the job, not warn: a warning leaves the downstream jobs skipped and the \
         run green, which is the silent no-release the report-file check used to catch: {bump_code}"
    );
    assert!(
        bump_code
            .contains("::error::cutver release bump wrote no usable 'released' step output; nothing was published."),
        "the guard must fail with the actionable `::error::` line that says nothing was published: \
         an exit without it surfaces as a bare step failure with no cause: {bump_code}"
    );
    assert!(
        !bump_code.contains("grep -q '^released='"),
        "the guard must not regress to matching the bare `released=` prefix: an empty value passes it \
         and every downstream job is skipped on a green run: {bump_code}"
    );
}

/// #259/S1: an argument array the call never expands publishes the release from the version job.
///
/// `--defer-publish` is what keeps this job harmless, and it only defers if it reaches the command:
/// the flag sitting in `args` while the invocation runs `cutver release bump <level>` creates the tag,
/// publishes the crate and fires `on_post_release` before a single smoke has run.
#[test]
fn the_bump_call_expands_the_defer_flag_it_declares() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let bump_code = code(step_containing(version, "cutver release bump"));

    assert!(
        bump_code.contains("args=(--defer-publish)"),
        "the bump step must declare `--defer-publish`: without it `cutver release bump` runs the tag, the \
         registry and `on_post_release` inside the version job"
    );
    let call = bump_code
        .lines()
        .find(|line| line.contains("cutver release bump \"${{ inputs.bump || 'auto' }}\""))
        .unwrap_or_else(|| {
            panic!("the version job must invoke `cutver release bump` with the requested bump level: {bump_code}")
        });
    assert!(
        call.contains("\"${args[@]}\""),
        "the `cutver release bump` invocation must expand the argument array: a flag left in `args` and \
         never passed to the command is the same as no flag, and the bump publishes irreversibly \
         before smoke runs: {call}"
    );
}

/// S1: a dispatch that names a channel runs the bump on that channel.
///
/// The argv is the contract, not the presence of a flag: `--channel alpha` has to be two arguments
/// after `--defer-publish`, exactly as `cutver release bump --channel` parses them. Without it the workflow
/// cuts a stable version from a dispatch that asked for an alpha, which is the whole ladder lost
/// silently — the release is green, published, and not the prerelease the maintainer requested.
#[test]
fn a_dispatch_channel_reaches_the_bump_arguments() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = step_containing(version, "cutver release bump");

    // The dry run is the first dispatch of the ladder: it has to read the plan for the channel it
    // was asked about, so the flag cannot be skipped when `--dry-run` is set.
    for (dry_run, expected) in [
        (
            "false",
            vec![
                "release",
                "bump",
                "minor",
                "--defer-publish",
                "--channel",
                "alpha",
                "--package",
                "cutver",
            ],
        ),
        (
            "true",
            vec![
                "release",
                "bump",
                "minor",
                "--defer-publish",
                "--dry-run",
                "--channel",
                "alpha",
                "--package",
                "cutver",
            ],
        ),
    ] {
        let arguments = bump_arguments(
            step,
            &[
                ("bump", "minor"),
                ("channel", "alpha"),
                ("dry_run", dry_run),
                ("package", "cutver"),
            ],
        );
        assert_eq!(
            arguments, expected,
            "a dispatch with `channel: alpha` and `dry_run: {dry_run}` must run `cutver release bump` with \
             `--channel alpha`: the bump step is the only place the channel can enter the release, and \
             a run that drops it publishes a stable version instead of the requested prerelease"
        );
    }
}

/// S1: an untouched dispatch runs today's argv, byte for byte.
///
/// This is the other half of the channel pin, and the half a `contains("--channel")` cannot see: a
/// flag appended outside its guard, or a call line that grew a suffix, still satisfies every string
/// the rest of this file looks for while every dispatch that sets no channel changes what it
/// publishes. The empty channel must contribute no argument at all — not an empty one.
#[test]
fn an_empty_channel_keeps_todays_bump_arguments() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = step_containing(version, "cutver release bump");

    for (bump, dry_run, expected) in [
        (
            "auto",
            "false",
            vec!["release", "bump", "auto", "--defer-publish", "--package", "cutver"],
        ),
        (
            "minor",
            "true",
            vec![
                "release",
                "bump",
                "minor",
                "--defer-publish",
                "--dry-run",
                "--package",
                "cutver",
            ],
        ),
    ] {
        let arguments = bump_arguments(
            step,
            &[
                ("bump", bump),
                ("channel", ""),
                ("dry_run", dry_run),
                ("package", "cutver"),
            ],
        );
        assert_eq!(
            arguments, expected,
            "a dispatch with no channel must run exactly the argv it runs today, `{expected:?}`: the \
             channel is appended only when it is set, and an empty value that still contributed an \
             argument would hand `cutver release bump` a channel it never meant to publish on"
        );
    }
}

/// S1: every job output must read a key `cutver release bump` writes, from the step that ran it.
///
/// The bump step appends `released`, `deferred`, `version`, `channel`, `tag` and `commit` to
/// `$GITHUB_OUTPUT` (phase 4A of #326). An output pointing at another step, or naming a key nobody writes, resolves
/// to an empty string, and the `needs.version.outputs.*` gate it feeds then skips the release it was
/// supposed to run.
#[test]
fn every_version_job_output_reads_a_key_the_tool_writes() {
    /// The keys `cutver release bump` writes to `$GITHUB_OUTPUT`.
    const WRITTEN: [&str; 6] = ["released", "deferred", "version", "channel", "tag", "commit"];
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let outputs = declared_outputs(version);

    for key in ["tag", "released", "version", "commit"] {
        let expected = format!("${{{{ steps.cutver.outputs.{key} }}}}");
        let value = outputs
            .iter()
            .find(|(declared, _)| declared == key)
            .map(|(_, value)| value.as_str())
            .unwrap_or_else(|| {
                panic!(
                    "the version job must keep its `{key}` output: every downstream job reads \
                     `needs.version.outputs.{key}`, and a missing output is an empty string"
                )
            });
        assert_eq!(
            value, expected,
            "`{key}` must read `{expected}`: the bump step owns the release result, so a value taken \
             from any other step is empty and the release it gates never runs"
        );
    }

    for (key, value) in &outputs {
        let Some(reference) = value.strip_prefix("${{ steps.") else {
            // A constant output (`notes`) reads no step at all.
            continue;
        };
        let (step, output) = reference
            .split_once(".outputs.")
            .unwrap_or_else(|| panic!("`{key}` must read `steps.<id>.outputs.<name>`, not `{value}`"));
        assert_eq!(
            step, "cutver",
            "`{key}` must read the step that carries `id: cutver`, not `{step}`: no other step wrote \
             a release result, so the output is empty"
        );
        let output = output.trim_end_matches(" }}");
        assert!(
            WRITTEN.contains(&output),
            "`{key}` must read a key `cutver release bump` writes ({WRITTEN:?}), not `{output}`: an unwritten \
             key resolves to an empty string and skips the jobs gated on it"
        );
    }
}

/// The only job that publishes must run after every verification job, on one exact `needs:` line:
/// a leg added here but left out there runs red while the release goes public anyway.
#[test]
fn the_publish_job_waits_for_every_verification_job() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");
    let needs = format!("    needs: [{}]", VERIFIED_BEFORE_PUBLISHING.join(", "));
    assert!(
        publish.contains(&format!("\n{needs}\n")),
        "the publish job must declare exactly `{needs}`: a smoke that fails has to leave the tag, \
         the crate and the draft unpublished"
    );
    for id in VERIFIED_BEFORE_PUBLISHING {
        assert!(
            workflow.contains(&format!("\n  {id}:\n")),
            "the publish job needs `{id}`, which must still exist as a job"
        );
    }
    assert!(
        publish.contains("if: needs.version.outputs.released == 'true'"),
        "a dry run must publish nothing: the job stays gated on the reported `released`"
    );
}

/// The tag no longer exists while the build and smoke jobs run, so they must check out the release
/// commit. A `ref: needs.version.outputs.tag` there resolves to nothing and the run dies before the
/// verification it exists to perform.
#[test]
fn the_built_artifacts_come_from_the_release_commit() {
    let workflow = repo_text(".github/workflows/release.yml");
    for id in ["build-plugins", "smoke-plugins"] {
        let slice = job(&workflow, id);
        let checkout = slice
            .find("uses: actions/checkout@v7")
            .unwrap_or_else(|| panic!("the `{id}` job must check out"));
        let rest = &slice[checkout..];
        let step = &rest[..rest.find("\n      - ").unwrap_or(rest.len())];
        assert!(
            step.contains("ref: ${{ needs.version.outputs.commit }}"),
            "the `{id}` job must check out the release commit: {step}"
        );
        assert!(
            !step.contains("needs.version.outputs.tag"),
            "the `{id}` job must not check out by tag: that ref does not exist until the publish \
             job creates it: {step}"
        );
    }
}

/// The irreversibility order #259 is about: the tag and the crate first, the assets into the draft,
/// and only then the draft made public. A public release without its assets cannot be undone.
#[test]
fn the_tag_the_crate_and_the_draft_are_published_after_verification() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");
    let closing = publish.find("cutver release publish --tag").expect("the closing phase");
    let assets = publish
        .find("Download all asset artifacts")
        .expect("asset download step");
    let upload = publish
        .find("gh release upload \"$TAG\" dist/* --clobber")
        .expect("upload step");
    let promote = publish.find(PROMOTE_STABLE).expect("promotion step");
    assert!(
        closing < assets && assets < upload && upload < promote,
        "`cutver release publish` creates the tag and the crate, the assets land in its draft, and only then \
         is the draft promoted"
    );
    assert!(
        publish.contains("--commit \"${{ needs.version.outputs.commit }}\""),
        "`cutver release publish` must name the commit the verification jobs built, or it can tag a commit \
         nobody tested"
    );
    assert!(
        publish.contains("name: release-notes"),
        "the publish job must download the rendered notes: they are the body `on_post_release` \
         releases, not a second copy of the changelog"
    );
    assert!(
        publish.contains("path: ${{ runner.temp }}")
            && publish.contains("cat \"${{ runner.temp }}/RELEASE_NOTES.md\" | cutver release publish")
            && publish.contains("--notes-file -"),
        "the notes must be downloaded outside the checkout and streamed into `cutver release publish`: \
         handing the guard a notes path makes it the one input it has to excuse, and `cargo publish` \
         in `[publish].commands` runs its own clean-tree check that knows nothing about that \
         exemption (#302, #306)"
    );
}

/// The step that puts the gate verdicts into the release, and the directory the artifact lands in.
const ATTACH_UPLOAD: &str = "gh release upload \"$TAG\" \"${files[@]}\" --clobber";
const ATTESTATION_DIR: &str = ".cutver/attestations";

/// S1 (`odd/tasks/attestations-travel-with-release.md`): the verdicts `publish` refused to proceed
/// without must travel with the release.
///
/// They lived only in the run's `attestations` artifact and in a gitignored `.cutver/`, so a reader
/// who downloaded the release could verify the bytes and not see that the smoke matrix passed for
/// that commit. The step has to run once the release exists and before the draft becomes public,
/// read the directory the artifact lands in, and bind every file to the release commit: a verdict
/// for another commit is not the one this release enforced.
#[test]
fn the_release_carries_the_gate_verdicts_it_enforced() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");
    // Panics with "no step in this job body runs" when the step is gone, which is what deleting the
    // attach step in a later edit looks like: every other pin here would stay green.
    let step = step_containing(publish, ATTACH_UPLOAD);
    let script = run_script(step);

    // Ordering on the job body, comments dropped: a comment naming the command would otherwise
    // satisfy the `find` and place a step that never runs.
    let body = code(publish);
    let created = body.find("cutver release publish --tag").expect("the closing phase");
    let assets = body
        .find("gh release upload \"$TAG\" dist/* --clobber")
        .expect("the asset upload step");
    let attach = body.find(ATTACH_UPLOAD).expect("the attestations attach step");
    let promote = body.find(PROMOTE_STABLE).expect("the promotion step");
    assert!(
        created < attach && assets < attach && attach < promote,
        "the verdicts must land after the plugin created the draft in `cutver release publish` and next to \
         the archives, and before the draft is promoted: a release that went public without them \
         cannot be given them afterwards, and announcing a gate it did not carry is the gap this \
         step closes"
    );

    // The download step is the only copy of the files — `.cutver/` is gitignored, so nothing is in
    // the tree `cutver release publish` validated — so the reader and the writer must name one directory.
    let download = step_containing(publish, "name: attestations");
    assert!(
        download.contains(&format!("path: {ATTESTATION_DIR}")) && script.contains(ATTESTATION_DIR),
        "the artifact must download to the directory the attach step reads (`{ATTESTATION_DIR}`): \
         a path that drifted from `[gates] dir` attaches nothing, or fails the step on a directory \
         no artifact ever wrote: {download}"
    );

    // A missing file is refused here rather than uploaded as nothing: `cutver release publish` already fails
    // closed on a declared gate it holds no verdict for (`crates/cutver-core/src/bump/exec/guard.rs`), so an empty
    // directory at this point means the artifact download lost the files.
    let guard = script
        .find("if [ ! -e ")
        .unwrap_or_else(|| panic!("the attach step must test for its files before uploading: {script}"));
    let uploads = script
        .find("gh release upload")
        .unwrap_or_else(|| panic!("the attach step must upload through `gh`: {script}"));
    assert!(
        guard < uploads,
        "the empty-directory test must come before the upload: an upload of no files leaves a \
         release whose page lists the gates it passed and carries no verdict, silently: {script}"
    );

    // Bound to the release commit, not to whatever the artifact held: the files come from another
    // job, and a verdict recorded for another commit says nothing about the one being tagged.
    assert!(
        step.contains("COMMIT: ${{ needs.version.outputs.commit }}"),
        "the attach step must receive the release commit as COMMIT, the same way it receives TAG: \
         a step that has to re-derive it from `HEAD` would compare against the runner's copy: {step}"
    );
    assert!(
        script.contains("$COMMIT") && script.contains("for file in") && !script.contains("HEAD"),
        "every attached file must be checked against `$COMMIT` in a loop and never against `HEAD`: \
         a stale artifact would otherwise attach a verdict this release never enforced: {script}"
    );
}

/// #259/S1: the publish job runs on its own runner, so it prepares its own copy of the CLI.
///
/// `cutver release publish` shells out to the built binary through PATH and fails closed on the
/// `[plugins.github-publish]` declaration without the restored plugin artifacts. Moving the
/// closing step above the PATH export or above `cutver plugin restore` used to leave every other
/// assertion in this file green, because they are all scoped to the `version` job.
#[test]
fn the_closing_job_prepares_the_cli_it_runs() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");
    let built = publish
        .find("Build the CLI from the release commit")
        .expect("the publish job must build the CLI it runs");
    let on_path = publish
        .find("Put the built CLI first on PATH")
        .expect("the publish job must put the built CLI on PATH");
    let restored = publish
        .find("run: cutver plugin restore")
        .expect("the publish job must hydrate the declared plugins");
    let notes = publish
        .find("name: release-notes")
        .expect("the publish job must download the rendered notes");
    let closing = publish.find("cutver release publish --tag").expect("the closing phase");
    assert!(
        built < on_path && on_path < restored && restored < notes && notes < closing,
        "the publish job must build the CLI, put it on PATH and restore the declared plugins before \
         `cutver release publish` runs: every step in between shells out to whatever `cutver` resolves, and \
         `cutver release publish` needs RELEASE_NOTES.md from the `release-notes` artifact to stream as its \
         notes"
    );
}

/// #259/S1: `cutver release publish` creates the tag with `git tag -a`, which needs an author identity.
///
/// The only `git config --global user.*` step lives in the `version` job, a different runner: the
/// publish job inherits no global config, so an annotated tag there fails with `unable to
/// auto-detect email address` — after the bump push, before the release exists. The identity is
/// also the #166 attribution, which is why it must be the release bot's and not the runner's.
#[test]
fn the_tag_creating_job_configures_the_git_identity() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");
    let closing = publish.find("cutver release publish --tag").expect("the closing phase");
    for needle in ["git config --global user.name", "git config --global user.email"] {
        let at = publish
            .find(needle)
            .unwrap_or_else(|| panic!("the publish job must configure the tag author with `{needle}`"));
        assert!(
            at < closing,
            "`{needle}` must run before `cutver release publish`: the tag it creates is annotated, and this \
             job inherits no global git identity"
        );
    }
}

/// The plugin owns release creation, so the workflow must fill that draft and publish it — not
/// create a second release. A leftover `softprops/action-gh-release` would race the plugin for the
/// same tag and fail with 422.
#[test]
fn the_plugin_owns_release_creation_and_the_workflow_publishes_its_draft() {
    let workflow = repo_text(".github/workflows/release.yml");
    assert!(
        !workflow.contains("softprops/action-gh-release"),
        "release.yml must not create the release: the github-publish plugin does, as a draft"
    );
    for needle in [
        "gh release view \"$TAG\" --json isDraft",
        "gh release upload \"$TAG\" dist/* --clobber",
        "gh release edit \"$TAG\"",
        "--draft=false",
    ] {
        assert!(workflow.contains(needle), "release.yml must keep `{needle}`");
    }
    // Assets must be uploaded before the draft becomes visible.
    let upload = workflow.find("gh release upload").expect("upload step");
    let publish = workflow.find("--draft=false").expect("publish step");
    assert!(
        upload < publish,
        "assets must be uploaded before the release is published"
    );
}

/// The guard must accept a draft, accept an already-published release as a retry, and fail only
/// when no release exists — while tolerating unexpected output rather than blocking a release on a
/// stray byte from `gh`.
#[test]
fn publish_guard_distinguishes_draft_published_and_missing() {
    let workflow = repo_text(".github/workflows/release.yml");
    for needle in [
        "if .isDraft then \"draft\" else \"published\" end",
        "draft|published) echo",
        "published)",
        "draft) ;;",
        "Could not read the release for $TAG",
        "Unexpected release state for $TAG",
        "Refusing to promote $TAG",
    ] {
        assert!(workflow.contains(needle), "release.yml must keep `{needle}`");
    }
    // An auth failure must surface gh's own message, never a fabricated "no release" verdict.
    assert!(
        workflow.contains("--json isDraft --jq 'if .isDraft then \"draft\" else \"published\" end' 2>&1"),
        "the state read must capture stderr so a 401 is diagnosable"
    );
    assert!(
        !workflow.contains("grep -qx true"),
        "a byte-exact match on `.isDraft` blocks the release on trailing whitespace"
    );
}

/// Every `gh release` step must authenticate and receive the tag; the publish job infers the
/// repository from the checkout, so a missing GH_TOKEN fails at the API rather than at the guard.
///
/// Three steps talk to `gh release`: the asset upload, the attach step that publishes the gate
/// verdicts (S1 of `odd/tasks/attestations-travel-with-release.md`) and the promotion. The count is
/// pinned so a fourth one added without either key fails here instead of mid-release.
#[test]
fn publish_steps_pass_gh_token_and_tag() {
    let workflow = repo_text(".github/workflows/release.yml");
    assert_eq!(
        workflow
            .matches("GH_TOKEN: ${{ steps.release-token.outputs.token || secrets.GITHUB_TOKEN }}")
            .count(),
        3,
        "the asset upload, the attestation attach and the promotion must all authenticate, falling \
         back to GITHUB_TOKEN"
    );
    assert_eq!(
        workflow.matches("TAG: ${{ needs.version.outputs.tag }}").count(),
        3,
        "every `gh release` step must receive the tag as TAG"
    );
}

/// The version job renders the entry once and saves it as an artifact. The publish job downloads it
/// and streams it into `cutver release publish`, whose `on_post_release` plugin creates the draft from it;
/// the promotion that follows only flips the draft state. Repeating the body there gave the release
/// a second owner — that is how `title_template` once came out dead.
#[test]
fn release_notes_artifact_is_kept_but_does_not_feed_the_promotion() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    assert!(
        version.contains("name: release-notes\n          path: RELEASE_NOTES.md"),
        "the version job must save RELEASE_NOTES.md as the `release-notes` artifact"
    );
    assert!(
        version.contains("cutver changelog latest --template .github/templates/cutver/RELEASE.md > RELEASE_NOTES.md"),
        "the version job must render the notes from the template cutver.toml names"
    );
    // The promotion is exactly the two channel commands, and nothing else: a `--title` or a
    // `--notes-file` here gives the release a second author, and any third `gh release edit` in this
    // job is a promotion nobody reviewed.
    let publish_job = job(&workflow, "publish");
    let promotions: Vec<&str> = publish_job
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("gh release edit \"$TAG\""))
        .collect();
    assert_eq!(
        promotions,
        vec![PROMOTE_STABLE, PROMOTE_PRERELEASE],
        "the promotion must be exactly `{PROMOTE_STABLE}` for a stable cut and \
         `{PROMOTE_PRERELEASE}` for a prerelease: a `--title`, a body or a fourth flag there \
         overrides the plugin that authored the release"
    );
}

/// The arms of the promotion's `case "$CHANNEL" in … esac`, as `(patterns, commands)`.
///
/// The promotion does not build an argv array, so the branch that picks the command *is* the
/// contract: both command literals sit in the same step, and a `contains` on either cannot tell the
/// stable arm from the prerelease one. Reading the arms is what a swapped or duplicated pattern
/// fails. A construct this reader does not model stops the test rather than being skipped.
fn channel_arms(step: &str) -> Vec<(String, Vec<String>)> {
    const HEAD: &str = "case \"$CHANNEL\" in";
    let script = run_script(step);
    let start = script
        .find(HEAD)
        .unwrap_or_else(|| panic!("the promotion must pick its command from the reported channel: {script}"))
        + HEAD.len();
    let mut arms: Vec<(String, Vec<String>)> = Vec::new();
    for line in script[start..].lines().map(str::trim) {
        if line == "esac" {
            return arms;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(patterns) = line.strip_suffix(')') {
            arms.push((patterns.to_string(), Vec::new()));
            continue;
        }
        if line == ";;" {
            continue;
        }
        let arm = arms
            .last_mut()
            .unwrap_or_else(|| panic!("`{line}` runs outside any channel arm of the promotion: {script}"));
        arm.1.push(line.to_string());
    }
    panic!("the channel `case` must close with `esac`: {script}")
}

/// S6: the promotion states the release state the channel asks for, and the publish job can only do
/// that because the bump step reports the channel.
///
/// GitHub cannot make a prerelease Latest — "the latest release is the most recent non-prerelease,
/// non-draft release" — but the draft arrives already marked prerelease only because the plugin
/// derives that flag from the version it is handed
/// (`plugins/github-publish/src/post_release.rs:78-80`). Two things nothing in this repository pins
/// then decide whether an alpha takes the Latest slot `uses: cutver/setup@v0` resolves:
/// `version: latest` defaults to it, and the mark is the only thing GitHub refuses to override.
/// Passing both flags here removes the first dependency; `the_publish_plugin_config_declares_no_prerelease_key`
/// removes the second. A stable cut asks for Latest explicitly and clears a prerelease mark an
/// earlier run could have left; a prerelease asks to stay marked and to never be Latest.
#[test]
fn the_promotion_publishes_by_channel() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let publish = job(&workflow, "publish");

    // The channel travels exactly like `released`, `tag` and `commit`: an output of the step that
    // ran `cutver release bump`, declared on the `version` job and read as `needs.version.outputs.*`.
    let channel = declared_outputs(version)
        .into_iter()
        .find(|(key, _)| key == "channel")
        .map(|(_, value)| value)
        .unwrap_or_else(|| {
            panic!(
                "the version job must declare a `channel` output: `cutver release bump` reports the channel \
                 the run produced, and without the output the publish job cannot know whether the \
                 release it promotes is Latest or a prerelease — `needs.version.outputs.channel` \
                 then renders empty for every run"
            )
        });
    assert_eq!(
        channel, "${{ steps.cutver.outputs.channel }}",
        "the `channel` output must read the step that ran `cutver release bump`: that step owns the release \
         result, so a value taken from anywhere else is empty and the promotion fails closed on \
         every stable release"
    );

    let step = step_containing(publish, "gh release edit \"$TAG\"");
    assert!(
        step.contains("CHANNEL: ${{ needs.version.outputs.channel }}"),
        "the promotion step must receive the reported channel as CHANNEL, the same way it receives \
         TAG: the command it runs is decided by the channel, and a step that has to re-derive it from \
         the tag string is the coupling this pin exists to prevent: {step}"
    );

    let arms = channel_arms(step);
    assert_eq!(
        arms.len(),
        3,
        "the promotion must declare exactly three channel arms — stable, the prerelease ladder, and \
         a fail-closed default: {arms:?}"
    );
    assert_eq!(
        arms[0],
        ("stable".to_string(), vec![PROMOTE_STABLE.to_string()]),
        "a stable release must be published as a non-prerelease Latest: `--prerelease=false` clears a \
         mark an earlier run could have left and `--latest=true` sets the slot explicitly, instead of \
         leaving both to whichever release GitHub happened to consider most recent"
    );
    assert_eq!(
        arms[1],
        ("alpha|beta|rc".to_string(), vec![PROMOTE_PRERELEASE.to_string()]),
        "every channel `cutver release bump --channel` accepts must publish as a marked prerelease that is \
         never Latest, or `0.22.0-alpha.1` takes the slot `uses: cutver/setup@v0` with `version: \
         latest` installs by default"
    );
    assert_eq!(arms[2].0, "*", "the last arm must be the catch-all: {arms:?}");
    let default_arm = &arms[2].1;
    assert!(
        default_arm.iter().any(|line| line.contains("exit 1")),
        "an unknown channel must fail the job, not fall through to a published release: a step that \
         continues here promotes a release whose state nobody decided: {default_arm:?}"
    );
    assert!(
        default_arm
            .iter()
            .any(|line| line.contains("::error::Refusing to promote")),
        "the catch-all must fail with an `::error::` line naming the release, the way the draft guard \
         above does: a bare exit surfaces as a step failure with no cause: {default_arm:?}"
    );
}

/// The guard every package-manager step carries: the channel `cutver release bump` reported decides,
/// scoped to the org-owned `cutver` GitHub App token so neither target falls back to `Row0902`.
const STABLE_ONLY_PACKAGING: &str =
    "if: needs.version.outputs.channel == 'stable' && steps.bot-token.outputs.token != ''";

/// The winget step's guard, which is the same channel rule without the token escape hatch.
///
/// A tap or a bucket that missed a release is corrected by the next stable one. A winget version that
/// was never submitted leaves `winget install cutver.cutver` serving an old package until a human
/// notices, and a green run is exactly what would hide it, so its missing secret fails the release.
const WINGET_STABLE_ONLY: &str = "if: needs.version.outputs.channel == 'stable'";

/// The generator and the submission, which are scripts with two callers since
/// `odd/tasks/winget-manifest-without-a-release.md` (S2): the release job and the dispatch-only
/// `.github/workflows/winget-resubmit.yml`. The fields are pinned in these two files — pinning the
/// workflow would now pin a call site, and a script that drifted would reach winget unnoticed.
const WINGET_MANIFEST_SCRIPT: &str = "scripts/winget-manifest.sh";
const WINGET_SUBMIT_SCRIPT: &str = "scripts/winget-submit.sh";
const WINGET_RESUBMIT_WORKFLOW: &str = ".github/workflows/winget-resubmit.yml";

/// One winget script's executable text, comments dropped.
///
/// The same rule `code()` applies to a workflow step: a pin that claims a command runs has to read
/// what runs, or the prose above the command satisfies it after the command is gone.
fn script_code(path: &str) -> String {
    code(&repo_text(path))
}

/// The two steps that write to a tap or a bucket, each with the `git clone` that proves it is one.
const PACKAGE_MANAGER_STEPS: [(&str, &str); 2] = [
    ("Update Homebrew tap formula", "cutver/homebrew-tap.git\" tap\n"),
    ("Update Scoop bucket manifest", "cutver/scoop-bucket.git\" scoop\n"),
];

/// D3/S8: the tap and the bucket are stable-only, and a prerelease says it skipped them. A
/// prerelease published as the tap's `version` hands `brew install cutver` an alpha nobody asked for.
/// The skip is announced because a step GitHub skips shows as "skipped" with no cause, which reads
/// like a missing token.
#[test]
fn the_package_manager_steps_publish_only_on_a_stable_channel() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");

    let dist_token = step_containing(publish, "Generate distribution bot token");
    for expected in ["id: bot-token", "owner: cutver", "homebrew-tap", "scoop-bucket"] {
        assert!(
            dist_token.contains(expected),
            "`Generate distribution bot token` must stay scoped to `cutver/homebrew-tap` and \
             `cutver/scoop-bucket` (missing `{expected}`): {dist_token}"
        );
    }

    // A third `git clone` added without a gate is the regression no per-step assertion can see. The
    // winget step below submits through the REST API, so it is a third surface and still not a third
    // clone: this count is what keeps a `git clone` of `microsoft/winget-pkgs` from arriving here.
    let clones = publish.matches("git clone \"https://x-access-token:").count();
    assert_eq!(
        clones, 2,
        "the publish job pushes to exactly two tap/bucket clones, found {clones}: a new surface has \
         to be gated like the other two"
    );

    for (name, clone) in PACKAGE_MANAGER_STEPS {
        let step = step_containing(publish, name);
        assert!(
            step.contains(clone),
            "`{name}` must still be the step that clones `{clone}`: {step}"
        );
        let guard = step
            .lines()
            .find(|line| line.trim_start().starts_with("if: "))
            .unwrap_or_else(|| panic!("`{name}` must gate itself on the reported channel: {step}"));
        assert_eq!(
            guard.trim(),
            STABLE_ONLY_PACKAGING,
            "`{name}` must run only on the channel `cutver release bump` reported, and still skip with no token"
        );
    }

    let notice = step_containing(publish, "Say the package-manager update was skipped");
    assert!(
        notice.contains("if: needs.version.outputs.channel != 'stable'"),
        "the skip is announced on every channel but stable, from the same reported value: {notice}"
    );
    let message = run_script(notice);
    for expected in ["::notice::", "Homebrew", "Scoop", "winget"] {
        assert!(
            message.contains(expected),
            "the skip must surface as an `::notice::` naming Homebrew, Scoop and winget and the file \
             each left alone, so a prerelease reads as a decision: {message}"
        );
    }
}

/// T12/S3/S8: winget is a fifth delivery surface, and the manifest it submits is pinned here because
/// `microsoft/winget-pkgs` validates every field on the other side of a pull request this repository
/// cannot re-run.
///
/// A field that drifted would be discovered by a moderator days later, in a repository where the fix
/// is a new pull request rather than a new commit here. The generation and the submission are the two
/// scripts `Publish the winget manifest` calls, so every field below is pinned in the script that
/// writes it: pinning the workflow would pin a call site.
#[test]
fn the_winget_manifest_carries_the_fields_winget_validates() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");

    // Ordering is a requirement, not tidiness: winget's validation downloads `InstallerUrl` to
    // compare it against `InstallerSha256`, and a draft release's assets are not downloadable yet.
    let promote = publish
        .find("Promote the draft release")
        .expect("the publish job must promote the draft before any surface links to it");
    let winget = publish
        .find("Publish the winget manifest")
        .expect("the publish job must publish the winget manifest");
    assert!(
        promote < winget,
        "the winget step must run after the release stops being a draft: a manifest submitted while \
         the assets are still a draft hands winget a 404 to hash"
    );

    let step = step_containing(publish, "Publish the winget manifest");
    let guard = step
        .lines()
        .find(|line| line.trim_start().starts_with("if: "))
        .unwrap_or_else(|| panic!("the winget step must gate itself on the reported channel: {step}"));
    assert_eq!(
        guard.trim(),
        WINGET_STABLE_ONLY,
        "the winget step is stable-only like the tap and the bucket, but it must not skip on a missing \
         token: a silently skipped submission is the failure mode this surface cannot afford"
    );

    let manifest = script_code(WINGET_MANIFEST_SCRIPT);
    let submit = script_code(WINGET_SUBMIT_SCRIPT);

    // S4: the sums come from the same file the Scoop step reads, never from a second measurement.
    for target in [
        "cutver-plugins-${VERSION}-windows-x86_64.zip",
        "cutver-plugins-${VERSION}-windows-arm64.zip",
    ] {
        assert!(
            manifest.contains(&format!("grep \"{target}\" \"${{DIST}}/SHA256SUMS\"")),
            "the generator must take the `{target}` hash from the `SHA256SUMS` of the directory it \
             was handed, the file the tap and the bucket already read: {manifest}"
        );
    }

    // The token is required, and the message names the one credential that works.
    for expected in ["secrets.WINGET_PKGS_TOKEN is missing", "public_repo", "::error::"] {
        assert!(
            submit.contains(expected),
            "a missing winget token must fail the submission with an `::error::` naming the classic \
             PAT scope, not exit with no cause: {submit}"
        );
    }

    // S2/S8: one build per package manager, and it is the plugin-enabled one.
    assert!(
        manifest.contains("ID=\"cutver.cutver\""),
        "the identifier is permanent once published, so it is pinned here: {manifest}"
    );
    assert!(
        !manifest.contains("cutver-${VERSION}-windows"),
        "the manifest must install the plugin-enabled archive, not the lean one every package manager \
         stopped using: {manifest}"
    );

    // The multi-file triplet `microsoft/winget-pkgs` requires, at the schema version it recommends.
    for manifest_type in ["version", "defaultLocale", "installer"] {
        assert!(
            manifest.contains(&format!("ManifestType: {manifest_type}")),
            "the repository prohibits a singleton manifest, so the `{manifest_type}` file is one of \
             the three a submission must carry: {manifest}"
        );
    }
    let schema = manifest.matches("ManifestVersion: 1.28.0").count();
    assert_eq!(
        schema, 3,
        "all three files must declare the schema winget-pkgs recommends, found {schema}: a mixed \
         set is rejected before a moderator sees it"
    );

    // A zip holding a portable exe, which is what the release assets are.
    assert!(
        manifest.contains("InstallerType: zip"),
        "the Windows assets are zips: {manifest}"
    );
    let nested = manifest.matches("NestedInstallerType: portable").count();
    assert_eq!(
        nested, 2,
        "each architecture's node must say what the archive holds, found {nested}: {manifest}"
    );
    let aliases = manifest
        .lines()
        .filter(|line| line.trim() == "PortableCommandAlias: cutver")
        .count();
    assert_eq!(
        aliases, 2,
        "`winget install` must put `cutver` on PATH, one alias per architecture, found {aliases}"
    );

    // The nested path carries the archive's own directory, with the separator winget's merged
    // manifests use: a bare `cutver.exe` is a path that does not exist inside the zip.
    for archive in ["${WIN_X64}", "${WIN_ARM}"] {
        assert!(
            manifest.contains(&format!("RelativeFilePath: {archive}\\cutver.exe")),
            "the nested file must name `{archive}\\cutver.exe`, the directory the archive actually \
             contains: {manifest}"
        );
    }

    // Each architecture carries its own sum and its own URL: swapping them installs a binary whose
    // hash does not match, which is exactly what validation would reject.
    let (mut architecture, mut sums, mut urls) = (String::new(), Vec::new(), Vec::new());
    for line in manifest.lines().map(str::trim) {
        if let Some(arch) = line.strip_prefix("- Architecture: ") {
            architecture = arch.to_string();
        } else if let Some(sum) = line.strip_prefix("InstallerSha256: ") {
            sums.push((architecture.clone(), sum.to_string()));
        } else if let Some(url) = line.strip_prefix("InstallerUrl: ") {
            urls.push((architecture.clone(), url.to_string()));
        }
    }
    let expected = [
        ("x64".to_string(), "${SHA_WIN_X64}".to_string()),
        ("arm64".to_string(), "${SHA_WIN_ARM}".to_string()),
    ];
    assert_eq!(sums, expected, "one sum per architecture, each its own: {sums:?}");
    let expected_urls = [
        ("x64".to_string(), "${WIN_X64}.zip".to_string()),
        ("arm64".to_string(), "${WIN_ARM}.zip".to_string()),
    ];
    let urls: Vec<(String, String)> = urls
        .into_iter()
        .map(|(arch, url)| (arch, url.rsplit('/').next().unwrap_or_default().to_string()))
        .collect();
    assert_eq!(
        urls, expected_urls,
        "each architecture must point at its own archive: {urls:?}"
    );

    // S7: the manifest lives in a repository this project does not own. It is written through the
    // API, so the two-clone pin above stays true and no clone of winget-pkgs enters the job.
    assert!(
        submit.contains("repos/microsoft/winget-pkgs/forks")
            && submit.contains("gh pr create --repo microsoft/winget-pkgs"),
        "the submission must fork and open a pull request against `microsoft/winget-pkgs`: {submit}"
    );
    assert!(
        !submit.contains("git clone"),
        "the submission writes through the API instead of cloning a repository of thousands of \
         manifests: {submit}"
    );
}

/// T3/S6: the two sums are pinned by identity, not by variable name.
///
/// The first version of the test above only required both greps to exist, so swapping the two
/// archives — the x64 node shipping the arm64 build — stayed green. winget would reject that after a
/// moderator had already looked at it, which is the most expensive place to find it.
#[test]
fn the_winget_manifest_reads_each_architectures_own_sum_and_archive() {
    let manifest = script_code(WINGET_MANIFEST_SCRIPT);
    for (variable, target) in [
        ("SHA_WIN_X64", "cutver-plugins-${VERSION}-windows-x86_64.zip"),
        ("SHA_WIN_ARM", "cutver-plugins-${VERSION}-windows-arm64.zip"),
        ("WIN_X64", "cutver-plugins-${VERSION}-windows-x86_64"),
        ("WIN_ARM", "cutver-plugins-${VERSION}-windows-arm64"),
    ] {
        assert!(
            manifest.lines().any(|line| {
                let line = line.trim_start();
                line.starts_with(&format!("{variable}=")) && line.contains(target)
            }),
            "`{variable}` must be spelled from `{target}` and nothing else: swapping the two ships a \
             binary whose hash is the other architecture's: {manifest}"
        );
    }
}

/// T1/T3: the fields winget validates beyond the shape the test above already pins.
///
/// Each of these survived a mutant while the first version of the pin was in place: the repository
/// path, the version, the locale pair and the notes URL, which pointed at `/releases/download/` once
/// and was only caught by running the block by hand.
#[test]
fn the_winget_manifest_declares_the_version_path_locale_and_notes_url() {
    let manifest = script_code(WINGET_MANIFEST_SCRIPT);
    let submit = script_code(WINGET_SUBMIT_SCRIPT);
    assert!(
        submit.contains("DIR=\"manifests/c/cutver/cutver/${VERSION}\""),
        "winget-pkgs only serves a manifest under the path its identifier names, partition letter \
         included: {submit}"
    );
    let versions = manifest.matches("PackageVersion: ${VERSION}").count();
    assert_eq!(
        versions, 3,
        "all three manifests must declare the released version, found {versions}: a version file and \
         an installer file that disagree are rejected before a moderator sees them: {manifest}"
    );
    assert!(
        manifest.contains("DefaultLocale: en-US") && manifest.contains("PackageLocale: en-US"),
        "the default locale and the locale file must name the same locale: {manifest}"
    );
    assert!(
        manifest.contains("NOTES=\"https://github.com/cutver/cutver/releases/tag/${TAG}\""),
        "the release-notes URL is `/releases/tag/`, not `/releases/download/`: {manifest}"
    );
    assert!(
        manifest.contains("ReleaseNotesUrl: ${NOTES}"),
        "the locale file must carry the notes URL the generator resolved: {manifest}"
    );
    // `microsoft/winget-pkgs#493285` was labelled `URL-Validation-Error` because the license URL, an
    // HTML blob page on github.com, answered 503 to the validator. A raw file pinned to the release's
    // own tag is what that fetcher wants, and it is also the version-correct file: the blob page at
    // `main` describes whatever the branch holds now, not the release the manifest describes.
    assert!(
        manifest.contains("LicenseUrl: https://raw.githubusercontent.com/cutver/cutver/${TAG}/LICENSE"),
        "the license URL must be the raw file at this release's tag, not the `/blob/main/` page the \
         validator answered 503 for: {manifest}"
    );
}

/// The first line of each manifest is the schema header for its own `ManifestType`.
///
/// `microsoft/winget-pkgs#493180` failed `02. Manifest Validation` with `SchemaHeaderNotFound` three
/// times because every file opened with `PackageIdentifier:` instead. The header is also the one line
/// a heredoc can silently break: these are unquoted, so an unescaped `$schema` expands to nothing and
/// emits `=https://…`, which looks like a header and is not one.
#[test]
fn the_winget_manifest_opens_with_the_schema_header_each_file_needs() {
    // The script's raw text, not `code()`: the header *is* a comment, and `code()` drops those on
    // purpose so a pin reads what executes. A header is the one line that must survive as a comment,
    // so this is the exception and it is spelled out here.
    let script = repo_text(WINGET_MANIFEST_SCRIPT);
    let lines: Vec<&str> = script.lines().map(str::trim).collect();
    for (file, manifest_type) in [
        ("${ID}.yaml", "version"),
        ("${ID}.locale.en-US.yaml", "defaultLocale"),
        ("${ID}.installer.yaml", "installer"),
    ] {
        let open = format!("cat <<EOF > \"$OUT/{file}\"");
        let start = lines
            .iter()
            .position(|line| line.starts_with(&open))
            .unwrap_or_else(|| panic!("the generator must write `{file}`: {script}"));
        let header = format!(
            "# yaml-language-server: \\$schema=https://aka.ms/winget-manifest.{manifest_type}.1.28.0.schema.json"
        );
        assert_eq!(
            lines.get(start + 1),
            Some(&header.as_str()),
            "`{file}` must open with the `{manifest_type}` schema header, escaped so the heredoc emits a \
             literal `$schema`: the validation pipeline rejects the manifest otherwise"
        );
    }
}

/// The failure mode the required token exists to prevent: a lookup that failed must fail the script,
/// never read as "a pull request is already open" and exit zero.
///
/// `[ "$(gh pr list …)" != "0" ]` swallows the failure: a rate limit or a 5xx yields an empty
/// string, the test is true, the submission announces a pull request that was never opened, and the
/// run is green. The count has to be captured on its own line, where a failure fails the script.
#[test]
fn a_failed_pull_request_lookup_never_reads_as_an_open_pull_request() {
    let workflow = repo_text(".github/workflows/release.yml");
    let submit = script_code(WINGET_SUBMIT_SCRIPT);
    assert!(
        !submit.contains("\"$(gh pr list"),
        "`gh pr list` inside a `$( … )` comparison swallows its own failure: capture the count in a \
         variable first, so a failed lookup fails the script: {submit}"
    );
    assert!(
        submit.contains("prs=$(gh pr list"),
        "the open pull requests must be counted in a variable the script can fail on: {submit}"
    );
    // The guard rests on `set -e`, in the step and in the script. A `shell:` override that drops `-e`
    // turns a failed lookup back into an empty count, which reads as "already open" and exits green;
    // an override that keeps `-e` is a different, correct choice and is allowed.
    let step_code = code(step_containing(
        job(&workflow, "publish"),
        "Publish the winget manifest",
    ));
    if let Some(override_key) = step_code.lines().find(|line| line.trim_start().starts_with("shell:")) {
        assert!(
            override_key.contains("-e"),
            "a `shell:` override must keep `-e`, or a failed lookup reads as an empty count and the \
             step exits green having opened nothing: {override_key}"
        );
    }
    assert!(
        !submit
            .lines()
            .any(|line| line.trim_start().starts_with("prs=") && line.contains("|| true")),
        "`prs=$(gh pr list …) || true` puts the swallowed failure back: the capture must be able to \
         fail the script"
    );
    // Every substitution whose failure the generator relies on the shell for is captured on its own
    // line, and every capture the submission relies on is captured outside the call that uses it.
    let manifest = script_code(WINGET_MANIFEST_SCRIPT);
    for capture in ["SHA_WIN_X64=", "SHA_WIN_ARM="] {
        assert!(
            manifest.lines().any(|line| {
                let line = line.trim_start();
                line.starts_with(capture) && line.contains("|| true")
            }),
            "`{capture}` must survive a failing grep, or `-e` aborts the script before the `::error::` \
             that says which sum is missing: {manifest}"
        );
    }
    assert!(
        !submit.contains("content=\"$(base64"),
        "a `base64` failure inside `-f content=\"$( … )\"` is swallowed by a successful PUT, which \
         commits an empty body and reports success: capture it on its own line: {submit}"
    );
    assert!(
        submit.contains("body=$(base64 -w0 \"$file\")") && submit.contains("-f content=\"$body\""),
        "the encoded manifest must be captured in a variable and handed to the PUT, or the negative \
         pin above is satisfied by any other spelling of the same swallow: {submit}"
    );
}

/// S2/S4: the release step is a call site, not a second copy of the generation.
///
/// The pins above moved into the two scripts, so the one thing left to prove about the workflow is
/// that it runs them. A step that grew its own heredoc back would keep every script pin green while
/// the manifest the release published came from somewhere else.
#[test]
fn the_winget_step_runs_the_scripts_instead_of_reimplementing_them() {
    let workflow = repo_text(".github/workflows/release.yml");
    let step = step_containing(job(&workflow, "publish"), "Publish the winget manifest");
    let script = run_script(step);
    for call in ["bash scripts/winget-manifest.sh", "bash scripts/winget-submit.sh"] {
        assert!(
            script.contains(call),
            "the winget step must run `{call}`, the same script a manual dispatch runs: {script}"
        );
    }
    for copied in [
        "cat <<EOF",
        "ManifestVersion:",
        "PackageIdentifier:",
        "InstallerSha256:",
        "gh pr create",
        "base64",
    ] {
        assert!(
            !script.contains(copied),
            "`{copied}` in the step means the generation or the submission was copied back into the \
             workflow, where a manual dispatch cannot reach it: {script}"
        );
    }
}

/// T3/S1/S5: a manual dispatch repairs a released version without a release of its own.
///
/// The manifest is a derived artifact, so the next defect winget's own pipeline finds is repaired by
/// dispatching this workflow against a tag that already exists — no version bump, no changelog and no
/// release whose only content is a manifest repair.
#[test]
fn the_resubmit_dispatch_repairs_a_released_version_without_a_release() {
    let workflow = repo_text(WINGET_RESUBMIT_WORKFLOW);
    let workflow_code = code(&workflow);

    let after_on = workflow_code
        .split_once("\non:\n")
        .map(|(_, rest)| rest)
        .expect("the resubmit workflow must declare its `on:` block");
    let triggers: Vec<&str> = after_on
        .lines()
        .take_while(|line| line.trim().is_empty() || line.starts_with("  "))
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert!(
        triggers.first().is_some_and(|line| line.trim() == "workflow_dispatch:"),
        "the repair is dispatched by hand: `workflow_dispatch` must be the trigger: {triggers:?}"
    );
    let trigger_text = triggers.join("\n");
    assert!(
        trigger_text.contains("\n      tag:\n") && trigger_text.contains("required: true"),
        "the dispatch takes the released tag it repairs, and requires it: {trigger_text}"
    );

    assert!(
        workflow_code.contains("permissions:\n  contents: read"),
        "reading the release's sums and this repository's scripts is all the job needs; anything wider \
         is a permission the workflow does not use: {workflow_code}"
    );
    assert!(
        workflow_code.contains("runs-on: ubuntu-latest"),
        "the repair runs on the same host the release job does: {workflow_code}"
    );
    assert!(
        workflow_code.contains("ref: ${{ github.event.repository.default_branch }}"),
        "the scripts must be the default branch's: a dispatch can be started on any branch, and a \
         branch's copy of the generator is not the one the next release writes: {workflow_code}"
    );
    assert!(
        workflow_code.contains("gh release download"),
        "the sums come from the release that tag already published, so the regenerated manifest can \
         never describe an archive the release does not carry: {workflow_code}"
    );
    for call in ["bash scripts/winget-manifest.sh", "bash scripts/winget-submit.sh"] {
        assert!(
            workflow_code.contains(call),
            "the dispatch must run `{call}`, the same script the release job runs: {workflow_code}"
        );
    }
    assert!(
        workflow_code.contains("secrets.WINGET_PKGS_TOKEN"),
        "the submission needs the classic `public_repo` PAT: a fork has to belong to a user: \
         {workflow_code}"
    );
    for forbidden in [
        // Both spellings of the bump: the deprecated one still reaches the same command through the
        // 2.0.0 shim (ADR-0008 rule 3), so a repair dispatch that regressed to it still cuts a release.
        "cutver release bump",
        "cutver bump",
        "gh release create",
        "gh release edit",
        "action-gh-release",
        "body_path:",
    ] {
        assert!(
            !workflow_code.contains(forbidden),
            "`{forbidden}` would make a manifest repair into a release, which is the outcome S1 \
             forbids: {workflow_code}"
        );
    }
}

/// S8: one build per package manager, and it is the plugin-enabled one.
///
/// `cutver` installed the lean archive, which asked a user to know what a WASM plugin is before
/// choosing a formula. The plugin build is a superset and its sums are already computed in the same
/// step, so nothing new is measured; the binary name, the conflict and the assertion stay.
#[test]
fn the_plain_package_installs_the_plugin_enabled_build() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");

    let brew = run_script(step_containing(publish, "git add Formula/cutver.rb"));
    let (mut urls, mut sums) = (Vec::new(), Vec::new());
    for line in brew.lines().map(str::trim) {
        if line.starts_with("url \"") {
            urls.push(line);
        } else if line.starts_with("sha256 \"") {
            sums.push(line);
        }
    }
    let targets = [
        "cutver-plugins-${VERSION}-macos-arm64.tar.gz",
        "cutver-plugins-${VERSION}-macos-x86_64.tar.gz",
        "cutver-plugins-${VERSION}-linux-musl-x86_64.tar.gz",
        "cutver-plugins-${VERSION}-linux-musl-arm64.tar.gz",
    ];
    assert_eq!(urls.len(), targets.len(), "one url per target: {urls:?}");
    for (url, target) in urls.iter().zip(targets) {
        assert!(
            url.contains(target),
            "`cutver` must install the plugin archive `{target}`, or a package-manager user gets \
             a binary that cannot run `cutver plugin`: {url}"
        );
    }
    assert_eq!(sums.len(), targets.len(), "one digest per target: {sums:?}");
    for sum in &sums {
        assert!(
            sum.contains("${SHA_PLUGIN_"),
            "the digest must be the plugin archive's own sum; a lean one beside a plugin url fails \
             `brew install`: {sum}"
        );
    }
    assert!(
        brew.matches("grep \"cutver-plugins-${VERSION}-").count() == 4,
        "the sums come from the `cutver-plugins-` lines of SHA256SUMS: {brew}"
    );
    for kept in ["bin.install \"cutver\"", "assert_match \"cutver #{version}\""] {
        assert!(
            brew.contains(kept),
            "the formula must keep `{kept}`: the asset changed, not the package"
        );
    }

    let scoop = run_script(step_containing(publish, "git add bucket/cutver.json"));
    let urls: Vec<&str> = scoop
        .lines()
        .filter(|line| line.contains("'url': ") && line.contains("download/${TAG}/"))
        .collect();
    assert_eq!(urls.len(), 2, "one url per architecture: {urls:?}");
    for (url, arch) in urls.iter().zip(["x86_64", "arm64"]) {
        assert!(
            url.contains(&format!("cutver-plugins-${{VERSION}}-windows-{arch}.zip")),
            "`scoop install cutver` must install the plugin-enabled archive: {url}"
        );
    }
    // `autoupdate` names the archive for a version it has not seen (`\$version`), so the release's
    // own directories are the ones with `${VERSION}` in them.
    let extracts: Vec<&str> = scoop
        .lines()
        .filter(|line| line.contains("'extract_dir': ") && line.contains("${VERSION}"))
        .collect();
    assert_eq!(extracts.len(), 2, "one extract_dir per architecture: {extracts:?}");
    for extract in extracts {
        assert!(
            extract.contains("cutver-plugins-${VERSION}-windows-"),
            "`extract_dir` is what points at the unpacked plugin archive: {extract}"
        );
    }
}

/// T14 (`odd/tasks/release-channel-dogfooding.md`): the one-release `cutver-plugins` shims are
/// retired once their deprecation window closed (`2026-12-01`), leaving one package per manager.
#[test]
fn the_cutver_plugins_shims_are_retired() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = job(&workflow, "publish");

    for retired in [
        "Update Homebrew tap plugin formula",
        "Formula/cutver-plugins.rb",
        "conflicts_with \"cutver-plugins\"",
        "Generate Scoop bucket plugin manifest",
        "bucket/cutver-plugins.json",
    ] {
        assert!(
            !publish.contains(retired),
            "the retired `cutver-plugins` shim marker `{retired}` must not return to `publish`: \
             each package manager ships one `cutver` package now"
        );
    }
}

/// S1/S3: the render step prefers a hand-written notes file for the tag being released and keeps the
/// template render as its fallback, in the same step.
///
/// The notes live at `.github/releases/<tag>.md`, so the path comes from the tag the bump step reported
/// and no convention has to be remembered. The template stays because the convention is optional: a
/// release with no notes file has to publish exactly the body it publishes today. A pin that only
/// checked the preferred path would let the fallback be deleted and would turn "optional with
/// fallback" into "required" — the next dispatch with no notes file would then copy an absent path
/// and publish nothing. Both halves are read from one step's code, because they are one decision.
#[test]
fn the_render_step_prefers_the_per_tag_notes_file_and_keeps_the_template_fallback() {
    const NOTES_NAME: &str = "notes=\".github/releases/${{ steps.cutver.outputs.tag }}.md\"";
    const PREFERRED: &str = "cp \"$notes\" RELEASE_NOTES.md";
    const TEMPLATE: &str = "cutver changelog latest --template .github/templates/cutver/RELEASE.md";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "name: Render the release notes"));

    assert!(
        step.contains(NOTES_NAME),
        "the render step must look for `.github/releases/<tag>.md` using the tag the bump step \
         reported: a fixed file name renders one release's notes for every release, and the file the \
         author committed is then read for one tag only: {step}"
    );
    assert!(
        step.contains("if [ -f \"$notes\" ]"),
        "the render step must test the notes file for existence before using it: copying an absent \
         path fails the step, so a dispatch with no notes file publishes no body at all: {step}"
    );
    let preferred = step.find(PREFERRED).unwrap_or_else(|| {
        panic!(
            "the render step must prefer the notes file when it exists: without it the notes are in \
             the tree, reviewed and never used, and the release ships the commit-level render anyway: {step}"
        )
    });
    let Some(template_line) = step.lines().find(|line| line.contains(TEMPLATE)) else {
        panic!(
            "the render step must keep `{TEMPLATE}` as its fallback, in this step: deleting it \
             turns an optional convention into a mandatory one, and a dispatch with no notes file \
             publishes no body: {step}"
        )
    };
    assert!(
        template_line.contains("> RELEASE_NOTES.md"),
        "the fallback must still write RELEASE_NOTES.md, which is the file the `release-notes` \
         artifact and `cutver release publish` consume: {template_line}"
    );
    let template = step
        .find(TEMPLATE)
        .expect("the fallback was found on a line of this step");
    assert!(
        preferred < template,
        "the preference must come before the template render, as the branch the existence test falls \
         through to: a render first makes every hand-written file dead: {step}"
    );
}

/// S3a: the template render must be the `else` branch of the existence test, not a line beside it.
///
/// Moving the render to a line after the `fi` keeps every string
/// `the_render_step_prefers_the_per_tag_notes_file_and_keeps_the_template_fallback` looks for, passes
/// this suite, and makes the preference dead: the render then runs on every dispatch, overwrites the
/// notes the author committed and every release ships the commit-level body the convention exists to
/// replace. The branch is what S2 promises, so this pin reads the lines in the order the shell takes
/// them instead of asking whether each string exists somewhere in the step.
#[test]
fn the_fallback_render_is_the_else_branch_of_the_existence_test() {
    const EXISTS: &str = "if [ -f \"$notes\" ]";
    const TEMPLATE: &str = "cutver changelog latest --template .github/templates/cutver/RELEASE.md";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "name: Render the release notes"));

    let (_, branch, end) = branch_of(&step, EXISTS);
    let render = step
        .lines()
        .position(|line| line.contains(TEMPLATE))
        .unwrap_or_else(|| panic!("the render step must keep `{TEMPLATE}` as its fallback: {step}"));
    assert!(
        branch < render && render < end,
        "the template render must sit between the `else` (line {}) and the `fi` (line {}) of \
         `{EXISTS}`, and it is on line {}: as a neighbour of that block it renders on every dispatch, \
         overwrites the notes the author committed and makes the preference dead, so every release \
         ships the commit-level body while the notes file sits unread in the tree: {step}",
        branch + 1,
        end + 1,
        render + 1
    );
}

/// S3a: `RELEASE_NOTES.md` has exactly one writer in the whole workflow, and it is the render step.
///
/// The `release-notes` artifact carries that one file to `cutver release publish`, which streams it as the
/// release body. A second writer — another step that redirects into the same path, or copies its own
/// source over it — means the body comes from two places and which one ships depends on the step
/// order, not on the file the author committed.
#[test]
fn only_the_render_step_writes_the_notes_file_the_artifact_carries() {
    const NOTES: &str = "RELEASE_NOTES.md";
    const REDIRECT: &str = "> RELEASE_NOTES.md";
    const COPY: &str = "cp \"$notes\" RELEASE_NOTES.md";

    /// The lines that write the notes file: a shell redirect into it, a copy that names it as the
    /// destination, or a `tee`. Reading it is not a write, and the artifact's `path:` and the `cat`
    /// in the publish job both legitimately name it.
    fn writers(text: &str) -> Vec<String> {
        text.lines()
            .map(str::trim)
            .filter(|line| {
                line.contains(NOTES)
                    && (line.contains(REDIRECT)
                        || line.contains(">RELEASE_NOTES.md")
                        || (line.starts_with("cp ") && line.ends_with(NOTES))
                        || line.contains("tee "))
            })
            .map(str::to_string)
            .collect()
    }

    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "name: Render the release notes"));
    let everywhere = writers(&code(&workflow));

    assert_eq!(
        everywhere.len(),
        2,
        "RELEASE_NOTES.md must have exactly two writes in the whole workflow — the redirect and the \
         copy that are the two halves of the preference: a third means another step writes the file \
         the `release-notes` artifact carries, so the release body comes from two places and the last \
         step to run decides which one ships: {everywhere:?}"
    );
    assert_eq!(
        code(&workflow).matches(REDIRECT).count(),
        1,
        "exactly one `{REDIRECT}` redirect must exist in release.yml: a second one renders some other \
         body over the notes the artifact carries"
    );
    assert_eq!(
        code(&workflow).matches(COPY).count(),
        1,
        "exactly one `{COPY}` must exist in release.yml: a second copy makes another source the \
         release body"
    );
    assert_eq!(
        writers(&step),
        everywhere,
        "both writes must live in the render step, not in a step beside it: the `release-notes` \
         artifact carries whatever that step wrote, so a writer elsewhere is a second author of the \
         release body: {step}"
    );
}

/// S2a: a notes file that exists but carries no text fails at the render step, not at the publish.
///
/// `cutver release publish --notes-file -` refuses an empty or whitespace-only stream (#306), and that
/// refusal lands after the bump push and every build and smoke leg: nineteen minutes into a dispatch
/// that then fails at its last step with the branch already moved. Failing here costs one dispatch.
/// The guard is `grep -q '[^[:space:]]'` and not `-s`, because a file holding a single newline passes
/// `-s` and is exactly the file the closing phase refuses.
///
/// It fails rather than falling through to the render because an empty file is an authoring mistake —
/// someone created the file and meant to fill it — so quietly shipping the template body would hide
/// the mistake behind a body nobody chose.
#[test]
fn an_empty_notes_file_fails_at_the_render_step() {
    const EXISTS: &str = "if [ -f \"$notes\" ]";
    const GUARD: &str = "if ! grep -q '[^[:space:]]' \"$notes\"; then";
    const ERROR: &str = "::error::$notes is empty; write the notes or delete the file so the template renders.";
    const COPY: &str = "cp \"$notes\" RELEASE_NOTES.md";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "name: Render the release notes"));

    assert!(
        !step.contains("[ -s \"$notes\" ]"),
        "the emptiness check must reject whitespace, not just zero bytes: `-s` accepts a file holding \
         only a newline, the artifact carries it, and `cutver release publish` refuses the stream at the end \
         of the release: {step}"
    );
    assert!(
        step.contains(GUARD),
        "the render step must test the notes file for content with `{GUARD}`: without it a file that \
         exists and carries nothing is copied to RELEASE_NOTES.md, and the release fails nineteen \
         minutes later inside `cutver release publish` with the bump already pushed: {step}"
    );
    let exists = step.find(EXISTS).expect("the existence test");
    let guard = step.find(GUARD).expect("the guard was found on a line of this step");
    let copy = step.find(COPY).expect("the preference copy");
    assert!(
        exists < guard && guard < copy,
        "the emptiness guard must run after the file is found and before it is copied: after the copy \
         the artifact already carries the empty body, and outside the `if` it rejects the absent file \
         the fallback exists for: {step}"
    );
    assert!(
        step.contains(ERROR),
        "the guard must fail with `{ERROR}`: an exit without a line naming the file surfaces as a bare \
         step failure, and nothing says which notes file is empty: {step}"
    );
    assert!(
        step.contains("exit 1"),
        "the guard must fail the step, not warn: an `::error::` annotation on a step that goes on to \
         render would leave the run green with no body: {step}"
    );
}

/// S2a: a notes file written for another tag is named, so a mis-named one is visible.
///
/// `.github/releases/0.21.0.md` for `v0.21.0` is the mistake this watches for: the tag's file is
/// absent, the fallback renders, and without a word the release ships the commit-level body while
/// the notes the author wrote sit in the tree. Naming the files that are there is what makes the
/// mismatch readable in the log.
///
/// A repository that never uses notes files must stay silent: the scan has to tolerate an absent or
/// empty `.github/releases` with no error and no output, or every release of every project without
/// the convention carries a warning about a directory that is not meant to exist.
#[test]
fn a_notes_file_for_another_tag_is_named_instead_of_silently_ignored() {
    const EXISTS: &str = "if [ -f \"$notes\" ]";
    const SCAN: &str = "for other in .github/releases/*.md; do";
    const SKIP: &str = "[ -f \"$other\" ] || continue";
    const GUARDED: &str = "if [ -n \"$existing\" ]; then";
    const WARNING: &str = "::warning::no notes file for ${{ steps.cutver.outputs.tag }}; .github/releases has: ";
    const TRAILER: &str = ". Rendering the template instead.";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "name: Render the release notes"));

    assert!(
        step.contains(SCAN),
        "the fallback branch must scan `.github/releases/*.md` for notes files of other tags: \
         without the scan a mis-named file is silently replaced by the commit-level render: {step}"
    );
    assert!(
        step.contains(SKIP),
        "the scan must skip the unmatched glob with `{SKIP}`: an absent directory leaves the pattern \
         literal, and a step that then names `.github/releases/*.md` as a notes file warns about a \
         directory no project without the convention has: {step}"
    );
    assert!(
        step.contains(GUARDED),
        "the warning must be emitted only when the scan found a file, guarded by `{GUARDED}`: an \
         unguarded echo warns on every release of a repository that keeps no notes files, and a \
         warning that always fires is a warning nobody reads: {step}"
    );
    assert!(
        step.contains(WARNING) && step.contains(TRAILER),
        "the warning must read `{WARNING}<the files>{TRAILER}`: it has to name the tag that has no \
         notes and the files that exist, and say which body renders instead, or the reader cannot \
         tell a mis-named file from a release that has none: {step}"
    );
    let (_, branch, end) = branch_of(&step, EXISTS);
    let lines: Vec<&str> = step.lines().collect();
    let warning = lines
        .iter()
        .position(|line| line.contains(WARNING))
        .expect("the warning was found on a line of this step");
    assert!(
        branch < warning && warning < end,
        "the warning belongs to the fallback branch (lines {}..{}): emitted in the preference branch \
         it describes a release that is using its notes file, and emitted after the `fi` it fires on \
         runs that took no fallback: {step}",
        branch + 1,
        end + 1
    );
    assert!(
        lines.iter().position(|line| line.contains(SCAN)).expect("the scan")
            < lines
                .iter()
                .position(|line| line.contains(GUARDED))
                .expect("the list guard"),
        "the guard has to read a list the scan already filtered, or the pattern itself becomes a \
         `has:` entry: {step}"
    );
}

/// The plugin authenticates with whatever token reaches it, so that token decides who the release
/// is attributed to. `secrets.GITHUB_TOKEN` publishes as github-actions[bot], which is the
/// attribution regression issue #166 removed. Both jobs that hand the plugin a token mint it
/// themselves and fail closed without it: an optional token is how 0.16.0 shipped under the wrong
/// identity, and how the tag push once reached the ruleset unauthenticated.
#[test]
fn the_plugin_authenticates_with_the_app_token() {
    let workflow = repo_text(".github/workflows/release.yml");
    const MANDATORY: &str = "GITHUB_TOKEN: ${{ steps.release-token.outputs.token }}";
    for id in ["version", "publish"] {
        let slice = job(&workflow, id);
        assert!(
            slice.contains("id: release-token"),
            "the `{id}` job must mint the app token it hands the plugin"
        );
        assert!(
            slice.contains(MANDATORY),
            "the `{id}` job must hand the plugin `{MANDATORY}`, with no fallback"
        );
    }
    assert!(
        !workflow.contains("GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}"),
        "a bare secrets.GITHUB_TOKEN attributes the release to github-actions[bot]"
    );
}

/// The plugin sets the release title from `title_template` when it creates the draft. The
/// promotion used to pass its own `--title`, which is what made that option dead: the release
/// shipped as `Release v0.17.0` while the configuration asked for `cutver 0.17.0`.
#[test]
fn the_promotion_does_not_override_the_title() {
    let workflow = repo_text(".github/workflows/release.yml");
    assert!(
        !workflow.contains("--title \"Release"),
        "the promotion must not pass its own title: cutver.toml owns it through title_template"
    );
    assert!(
        repo_text("cutver.toml").contains("title_template"),
        "the title must be declared where the plugin reads it"
    );
}

/// Delivery (S1/S2): the bump push must authenticate as the app, inside the version job.
///
/// The ruleset requires `CI gate` on `main` and the bump commit is created in this same job, so the
/// push can never carry a check run: it has to authenticate as the one bypass actor, the
/// `cutver-release` app. The token is mandatory, not opportunistic: an empty token or a fallback to
/// `secrets.GITHUB_TOKEN` only moves the failure to the push, where the ruleset rejects it after the
/// tag has already landed. Scoped to the job, because a literal elsewhere in the file keeps the test
/// green while the mechanism is dead.
#[test]
fn the_version_job_checkout_persists_the_app_token_in_that_job() {
    const LITERAL: &str = "token: ${{ steps.release-token.outputs.token }}";
    let workflow = repo_text(".github/workflows/release.yml");
    let start = workflow.find("\n  version:\n").expect("the version job must exist");
    let end = workflow[start + 1..]
        .find("\n  build-plugins:\n")
        .map(|i| start + 1 + i)
        .expect("the build-plugins job marks the end of the version job");
    let job = &workflow[start..end];

    let token_at = job
        .find("id: release-token")
        .expect("the version job must mint the app token");
    let checkout_at = job
        .find("uses: actions/checkout@v7")
        .expect("the version job must check out");
    assert!(
        token_at < checkout_at,
        "the app token must be minted before the version job's checkout"
    );

    // The minting step must not be skippable or tolerated when it fails: a soft failure leaves the
    // token empty, which is how the push used to arrive at the ruleset unauthenticated.
    let token_step_start = job[..token_at]
        .rfind("\n      - ")
        .map(|i| i + 1)
        .expect("the token minting step must start with a step marker");
    let token_step_rest = &job[token_step_start..];
    let token_step = &token_step_rest[..token_step_rest.find("\n      - ").unwrap_or(token_step_rest.len())];
    assert!(
        token_step.contains("uses: actions/create-github-app-token"),
        "`id: release-token` must belong to the app-token step: on any other step the output is empty and the checkout silently falls back: {token_step}"
    );
    assert!(
        !token_step.contains("continue-on-error"),
        "the token step must fail the job when the app credentials are missing, not continue: {token_step}"
    );

    let after = &job[checkout_at..];
    let block = &after[..after.find("\n      - ").unwrap_or(after.len())];
    assert!(
        block.contains(LITERAL),
        "the version job's own checkout must pass `{LITERAL}`: {block}"
    );
    assert!(
        !block.contains("secrets.GITHUB_TOKEN"),
        "the version job's checkout must not fall back to secrets.GITHUB_TOKEN: the ruleset only lets the app push, so the fallback hides the failure until the push is rejected: {block}"
    );
    assert!(
        !block.contains("persist-credentials: false"),
        "`persist-credentials: false` removes the credential `git push origin main --tags` needs"
    );

    // The guard is what turns a late, confusing rejection into an early actionable error: with a
    // guard-less step an empty token reaches the checkout and the run fails only at the push, after
    // the commit exists and the tag has landed.
    let guard_at = job
        .find("name: Require the release bot token")
        .expect("the version job must guard the app token before it builds");
    let guard_rest = &job[guard_at..];
    let guard = &guard_rest[..guard_rest.find("\n      - ").unwrap_or(guard_rest.len())];
    assert!(
        guard.contains("exit 1"),
        "the guard must fail the job when the token is empty: {guard}"
    );
}

/// The install smoke runs the binary a user would download, so the action that installs it is pinned to
/// a commit: a floating major tag can be moved to code nobody reviewed, and that code runs with the
/// release token in this job (#322).
#[test]
fn the_install_smoke_pins_its_action_by_commit() {
    let workflow = repo_text(".github/workflows/release.yml");
    let line = workflow
        .lines()
        .find(|line| line.trim_start().starts_with("uses: cutver/setup@"))
        .expect("the workflow must install the CLI to smoke it");

    let reference = line
        .trim_start()
        .trim_start_matches("uses: cutver/setup@")
        .trim()
        .to_string();
    assert!(
        reference.len() == 40 && reference.chars().all(|c| c.is_ascii_hexdigit()),
        "`cutver/setup` must be pinned to a 40-character commit sha, not `{reference}`: a tag can move, \
         and this step installs the binary the rest of the job runs"
    );
}

/// #300 S4: the `Restore` and `Doctor` steps never invoke a plugin, so the `GITHUB_TOKEN` block on
/// them is a redundant, removable line. The `run:` line is what makes that true — neither command
/// interpolates a variable — while the bump step, which does invoke the plugin, keeps exporting the
/// declared grants.
#[test]
fn the_diagnostic_steps_name_no_token() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    for command in ["run: cutver plugin restore", "run: cutver doctor --check-changelog"] {
        let at = version
            .find(command)
            .unwrap_or_else(|| panic!("the version job must run `{command}`"));
        let end = version[at..].find('\n').map_or(version.len(), |offset| at + offset);
        assert!(
            !version[at..end].contains('$'),
            "`{command}` must not interpolate the token it is handed: a removable line is one the \
             command never reads"
        );
    }
}

/// S2/T4 (`odd/tasks/release-notes-gates.md`): the notes gate runs before the bump, which is the
/// first write of the run.
///
/// "Bloquear ambos huecos antes del bump" is a position, not a flag: the same command after
/// `cutver release bump` fails a run whose bump commit is already pushed, so the release needs a revert
/// instead of a fix. The step is read from the `version` job and compared by index against the bump
/// call, because a literal anywhere else in the file — a job output, another job's step, the prose
/// around them — keeps a `contains` on the whole workflow green while the gate runs too late.
#[test]
fn the_notes_preflight_runs_before_the_bump_step() {
    const STEP: &str = "name: Release notes preflight";
    const CHECK: &str = "cutver doctor --check-notes";
    const BUMP: &str = "cutver release bump \"${{ inputs.bump || 'auto' }}\"";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, CHECK));

    assert!(
        step.contains(STEP),
        "the step that runs `{CHECK}` must be `{STEP}`: the gate is the only reason that step \
         exists, and a command hidden inside another step is one nobody reviews: {step}"
    );
    assert!(
        step.contains("id: notes-gate"),
        "the preflight must carry `id: notes-gate`, so a release log names the step that decided it: \
         {step}"
    );
    let gate = version
        .find(STEP)
        .unwrap_or_else(|| panic!("the version job must run `{STEP}`: {version}"));
    let bump = version
        .find(BUMP)
        .unwrap_or_else(|| panic!("the version job must run `{BUMP}`: {version}"));
    assert!(
        gate < bump,
        "the notes preflight must run before the bump step: `cutver release bump` commits, pushes and \
         reports the tag, so a gate after it fails a run whose write already landed — and the tag it \
         blocks is exactly the one that then has to be reverted by hand"
    );
}

/// T13 (`odd/tasks/release-channel-dogfooding.md`): the `--check-notes` help probe is retired now
/// that releases after `v0.22.0-rc.1` ship the flag. The preflight runs unconditionally with no
/// warning-only escape hatch.
#[test]
fn the_notes_preflight_runs_unconditionally_without_a_help_probe() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "cutver doctor --check-notes"));

    for retired in ["cutver doctor --help", "grep -q -- '--check-notes'", "::warning::"] {
        assert!(
            !step.contains(retired),
            "the notes preflight must run unconditionally without the retired probe `{retired}`: \
             {step}"
        );
    }
}

/// S2/T4: a binary that reports drift fails the step unconditionally — the gate must never become a
/// silent pass.
///
/// Three ways to lose this behind an annotation: run the check and drop its status (`|| true`, a
/// bare `continue-on-error`), run it and exit 0 with an `::error::`, or fail without saying what is
/// wrong. The status is kept whole — `2` is drift and `1` is a check that could not run.
#[test]
fn the_notes_preflight_fails_the_step_with_the_checks_exit_status() {
    const CALL: &str = "cutver doctor --check-notes || status=$?";
    const GUARD: &str = "if [ \"$status\" -ne 0 ]; then";
    const ERROR: &str = "::error::cutver doctor --check-notes exited $status:";
    const EXIT: &str = "exit \"$status\"";
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "cutver doctor --check-notes"));

    assert!(
        step.contains(CALL),
        "the preflight must run the check and keep its exit status (`{CALL}`): `2` is drift and `1` \
         is a check that could not run, and collapsing both into a pass is the gap S2 closes: {step}"
    );
    for swallowed in ["cutver doctor --check-notes || true", "continue-on-error"] {
        assert!(
            !step.contains(swallowed),
            "the drift failing the run must not be tolerated with `{swallowed}`: a binary that finds \
             drift blocks the bump: {step}"
        );
    }
    assert!(
        step.contains(GUARD),
        "the preflight must branch on the check's status with `{GUARD}`: a call whose status nobody \
         reads is the same as no gate: {step}"
    );
    assert!(
        step.contains(ERROR),
        "the failing path must annotate `{ERROR}…`: a bare exit surfaces as a step failure with no \
         cause, and the reader cannot tell drift from a check that could not run: {step}"
    );

    let lines: Vec<&str> = step.lines().collect();
    let at = |needle: &str| {
        lines
            .iter()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("`{needle}` was found on a line of this step: {step}"))
    };
    let (call, guard, error, exit) = (at(CALL), at(GUARD), at(ERROR), at(EXIT));
    assert!(
        call < guard && guard < error && error < exit,
        "the check must capture its status, guard on it, emit the error annotation, and exit with \
         that status in order: {step}"
    );
}
/// S2/T4, found in verification: the unsupported path's warning is a double-quoted `echo`, so a
/// backtick in its text is command substitution. The step as shipped ran `` `doctor --check-notes` ``
/// (command not found) and `` `cutver doctor --check-notes` `` (the very check it says cannot run),
/// and printed "does not advertise , so …" with the flag name gone.
#[test]
fn the_preflight_annotation_carries_no_shell_substitution() {
    let workflow = repo_text(".github/workflows/release.yml");
    let version = job(&workflow, "version");
    let step = code(step_containing(version, "cutver doctor --check-notes"));

    // Escaped backticks are the fix, not the defect: only one bash would treat as the start of a
    // substitution counts, and it does not when the character before it is a backslash.
    let unescaped = |text: &str| {
        text.char_indices()
            .any(|(at, character)| character == '`' && !text[..at].ends_with('\\'))
    };
    for line in step.lines() {
        assert!(
            !unescaped(line),
            "no unescaped backtick may survive in the preflight's executable lines: inside a \
             double-quoted `echo` it is command substitution, so the annotation would run the check \
             it says cannot run and print an empty spot where the flag name belongs. Escape it, as \
             the rest of this file does: {line}"
        );
    }
}

/// The verification of the refactor found two holes in it, and these are their pins.
///
/// A dispatch takes free text, so a prerelease tag would regenerate and submit a version the release
/// pipeline deliberately never publishes; and the submission deleted its branch before counting open
/// pull requests, which — because deleting a pull request's head branch closes it — made the
/// "refreshed in place" path unreachable and opened a second pull request for the same version.
#[test]
fn the_resubmit_dispatch_refuses_a_prerelease_tag() {
    let workflow = repo_text(WINGET_RESUBMIT_WORKFLOW);
    let script = code(&workflow);
    assert!(
        script.contains("is not a release tag."),
        "a tag that is not shaped like a release must be refused before anything is downloaded: {script}"
    );
    assert!(
        script.contains("is a prerelease. The winget package is stable-only"),
        "a prerelease tag must be refused by name: the release pipeline never publishes winget for \
         one, so there is nothing to repair and its version would be rejected downstream: {script}"
    );
    assert!(
        !script.contains("bash scripts/winget-manifest.sh \"${{ inputs.tag }}\""),
        "the input is free text and must reach the shell through `env:`, never interpolated into a \
         script: {script}"
    );
}

#[test]
fn the_submit_counts_open_pull_requests_before_touching_the_branch() {
    let script = script_code(WINGET_SUBMIT_SCRIPT);
    let count = script
        .find("prs=$(gh pr list")
        .expect("the submission must count the open pull requests");
    let delete = script
        .find("gh api -X DELETE")
        .expect("the submission recreates its branch for a version with no pull request");
    assert!(
        count < delete,
        "deleting a pull request's head branch closes the pull request, so a count taken afterwards \
         is zero and a second pull request opens for a version that already had one: {script}"
    );
}

/// `build-plugins` used to schedule both `x86_64-apple-darwin` and `aarch64-apple-darwin` on
/// `macos-latest` (arm64), competing for two runners in the same capacity-constrained pool while
/// `smoke-plugins` already ran `macos-x86_64` on `macos-15-intel`. Pin the Intel runner on the
/// build leg too so each release needs only one `macos-latest` runner per phase.
#[test]
fn macos_x86_64_builds_on_intel_to_avoid_dual_arm64_queue() {
    let workflow = repo_text(".github/workflows/release.yml");
    let build = job(&workflow, "build-plugins");
    let expected = "- os: macos-15-intel\n            target: x86_64-apple-darwin";
    assert!(
        build.contains(expected),
        "build-plugins must run `x86_64-apple-darwin` on `macos-15-intel` (matching smoke-plugins) \
         so a release does not contend for two `macos-latest` arm64 runners at once"
    );
}

/// #324 (T7 / P4): `cutver-mcp` ships beside `cutver` in every platform archive (covered by
/// `SHA256SUMS`), in the Homebrew formula, and is exercised by `run-plugins.sh`.
#[test]
fn build_plugins_packages_and_smokes_cutver_mcp_beside_cutver() {
    let workflow = repo_text(".github/workflows/release.yml");
    let build = code(job(&workflow, "build-plugins"));
    for required in [
        "cargo build --locked --release -p cutver-mcp --target ${{ matrix.target }}",
        "cp target/${{ matrix.target }}/release/cutver-mcp \"$OUT/\"",
        "Copy-Item \"target/${{ matrix.target }}/release/cutver-mcp.exe\" \"$out/\"",
    ] {
        assert!(
            build.contains(required),
            "build-plugins must build and package `cutver-mcp`: missing `{required}`"
        );
    }

    let publish = code(job(&workflow, "publish"));
    assert!(
        publish.contains("bin.install \"cutver-mcp\""),
        "Formula/cutver.rb must install `cutver-mcp` beside `cutver`"
    );
    assert!(
        publish.contains("data['bin'] = ['cutver.exe', 'cutver-mcp.exe']"),
        "Scoop bucket/cutver.json must shim both `cutver.exe` and `cutver-mcp.exe` on PATH"
    );

    let winget = script_code(WINGET_MANIFEST_SCRIPT);
    for archive in ["${WIN_X64}", "${WIN_ARM}"] {
        assert!(
            winget.contains(&format!("RelativeFilePath: {archive}\\cutver-mcp.exe")),
            "winget manifest must expose `{archive}\\cutver-mcp.exe` alongside `cutver.exe`"
        );
    }
    assert_eq!(
        winget
            .lines()
            .filter(|line| line.trim() == "PortableCommandAlias: cutver-mcp")
            .count(),
        2,
        "winget manifest must declare `PortableCommandAlias: cutver-mcp` for both x64 and arm64"
    );

    let smoke = repo_text(".github/scripts/release-smoke/run-plugins.sh");
    assert!(
        smoke.contains("cutver-mcp") && smoke.contains("\"method\":\"initialize\""),
        "run-plugins.sh must verify the sibling `cutver-mcp` binary answers `initialize`"
    );
    assert!(
        smoke.contains("\"protocolVersion\"")
            && smoke.contains("Cutver MCP server driving cutver ")
            && !smoke.contains("\"params\":{}")
            && !smoke.contains("\"cutverVersion\""),
        "run-plugins.sh must send a valid rmcp `initialize` handshake and assert `serverInfo.description`"
    );
}

#[test]
fn release_commits_and_tags_require_ssh_signing_before_mutating() {
    let workflow = repo_text(".github/workflows/release.yml");
    let required = [
        "RELEASE_SSH_SIGNING_KEY",
        "ssh-keygen -y -f",
        "git config --global gpg.format ssh",
        "git config --global commit.gpgsign true",
        "git config --global tag.gpgsign true",
    ];

    for (job_id, gate) in [
        ("version", "cutver release bump \"${{ inputs.bump || 'auto' }}\""),
        ("publish", "cutver release publish --tag"),
    ] {
        let body = code(job(&workflow, job_id));
        let gate_at = body
            .find(gate)
            .unwrap_or_else(|| panic!("job `{job_id}` must run `{gate}`"));
        for needle in required {
            let at = body
                .find(needle)
                .unwrap_or_else(|| panic!("job `{job_id}` must configure `{needle}`"));
            assert!(at < gate_at, "`{needle}` must run before `{gate}` in job `{job_id}`");
        }
    }
}

#[test]
fn the_release_attests_slsa_build_provenance_before_promotion() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = code(job(&workflow, "publish"));
    for permission in ["      id-token: write", "      attestations: write"] {
        assert!(
            publish.contains(permission),
            "the `publish` job must declare `{}` so `actions/attest@v4` can publish SLSA build provenance",
            permission.trim()
        );
    }
    let download_at = publish
        .find("Download all asset artifacts")
        .expect("the publish job must download all asset artifacts");
    let sums_at = publish
        .find("Generate SHA256SUMS")
        .expect("the publish job must generate SHA256SUMS");
    let attest_step = step_containing(&publish, "uses: actions/attest@v4");
    assert!(
        attest_step.contains("subject-path: 'dist/cutver-plugins-*'"),
        "the SLSA provenance step must attest `dist/cutver-plugins-*`: {attest_step}"
    );
    let attest_at = publish
        .find("uses: actions/attest@v4")
        .expect("the publish job must attest SLSA build provenance");
    let promote_at = publish
        .find(PROMOTE_STABLE)
        .expect("the publish job must promote the draft release");
    assert!(
        download_at < attest_at && sums_at < attest_at && attest_at < promote_at,
        "SLSA build provenance must run after downloading assets and generating SHA256SUMS, and \
         before promoting the draft release"
    );
}

#[test]
fn linux_arm64_builds_natively_on_ubuntu_arm_without_cross() {
    let workflow = repo_text(".github/workflows/release.yml");
    let build = code(job(&workflow, "build-plugins"));
    for target in ["aarch64-unknown-linux-gnu", "aarch64-unknown-linux-musl"] {
        let entry = format!("- os: ubuntu-24.04-arm\n            target: {target}");
        assert!(
            build.contains(&entry),
            "build-plugins must build `{target}` natively on `ubuntu-24.04-arm`"
        );
    }
    for forbidden in ["taiki-e/install-action@cross", "cross build", "gcc-aarch64-linux-gnu"] {
        assert!(
            !build.contains(forbidden),
            "build-plugins must not use `{forbidden}` now that Linux ARM64 builds natively"
        );
    }
    for required in [
        "if: matrix.target == 'x86_64-unknown-linux-musl' || matrix.target == 'aarch64-unknown-linux-musl'",
        "sudo apt-get update && sudo apt-get install -y musl-tools musl-dev",
        "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER: ${{ matrix.target == 'aarch64-unknown-linux-musl' && 'musl-gcc' || '' }}",
        "CC_aarch64_unknown_linux_musl: ${{ matrix.target == 'aarch64-unknown-linux-musl' && 'musl-gcc' || '' }}",
    ] {
        assert!(
            build.contains(required),
            "build-plugins must configure native musl tooling: missing `{required}`"
        );
    }
}

#[test]
fn the_attest_job_signs_and_verifies_gates_with_ed25519() {
    let workflow = repo_text(".github/workflows/release.yml");
    for job_id in ["version", "build-plugins", "publish"] {
        let body = code(job(&workflow, job_id));
        assert!(
            body.contains("--features plugins,attest-verify"),
            "job `{job_id}` must build `cutver` with `plugins,attest-verify`"
        );
    }

    let attest = code(job(&workflow, "attest"));
    for required in [
        "CUTVER_GATE_SIGNING_KEY: ${{ secrets.CUTVER_GATE_SIGNING_KEY }}",
        "CUTVER_GATE_SIGNING_KEY secret is missing",
        "--sign-key \"$key_path\"",
        "\"$bin\" gate verify --commit \"$COMMIT\"",
    ] {
        assert!(
            attest.contains(required),
            "attest job must sign and verify gates: missing `{required}`"
        );
    }

    let config = repo_text("cutver.toml");
    let parsed: toml::Value = toml::from_str(&config).expect("cutver.toml must parse");
    let trust = parsed
        .get("gates")
        .and_then(|g| g.get("trust"))
        .expect("cutver.toml must declare `[gates.trust]`");
    assert_eq!(
        trust.get("require_signed").and_then(toml::Value::as_bool),
        Some(true),
        "`[gates.trust] require_signed` must be true"
    );
    let keys = trust
        .get("public_keys")
        .and_then(toml::Value::as_array)
        .expect("`[gates.trust] public_keys` must be an array");
    assert!(
        !keys.is_empty()
            && keys
                .iter()
                .all(|k| k.as_str().is_some_and(|s| s.starts_with("ed25519:"))),
        "`[gates.trust] public_keys` must contain non-empty `ed25519:` entries"
    );
}

#[test]
fn release_smoke_scripts_point_to_existing_fixture_dir() {
    let fixture_rel = "crates/cutver-cli/tests/fixtures/release-smoke";
    let expected = format!("../../../{fixture_rel}");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");
    assert!(
        root.join(fixture_rel).is_dir(),
        "smoke fixture directory `{fixture_rel}` must exist"
    );
    for script in [
        ".github/scripts/release-smoke/run.sh",
        ".github/scripts/release-smoke/run-plugins.sh",
    ] {
        let body = repo_text(script);
        assert!(
            body.contains(&expected),
            "`{script}` must point `FIXTURE_SRC` to `{expected}`"
        );
    }
}

#[test]
fn cosign_installer_pins_exact_semver_tag() {
    let workflow = repo_text(".github/workflows/release.yml");
    let publish = code(job(&workflow, "publish"));
    let step = step_containing(&publish, "uses: sigstore/cosign-installer@");
    let reference = step
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("uses: sigstore/cosign-installer@"))
        .expect("publish job must install cosign via sigstore/cosign-installer")
        .trim();
    let version = reference.strip_prefix('v').unwrap_or("");
    assert!(
        semver::Version::parse(version).is_ok(),
        "`sigstore/cosign-installer` publishes exact semver tags (no floating `@v4`), got `@{reference}`"
    );
}
