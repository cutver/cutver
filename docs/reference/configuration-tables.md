# cutver.toml Configuration Tables

> Outcome first: one section per `cutver.toml` table, with every key, its type, its default and what
> the loader does with it, so a key is looked up instead of guessed. Discovery, precedence, the
> unknown-key rule and the canonical skeleton are on the
> [configuration reference](configuration.md), which indexes these sections.

## `[workspace]`

Controls how non-primary workspace members relate to the repository's primary version source ([ADR-0013](../adr/0013-workspace-table-globs-and-independent-member-versions.md)). Independent per-package *releases* (`--package`, per-package tags) remain deferred ([ADR-0002](../adr/0002-shared-version-with-path-filtered-changelogs.md)).

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `versioning` | `string` | `"lockstep"` | `"lockstep"` bumps and drift-checks members against the primary version; `"independent"` validates members while keeping their own versions untouched. |
| `release_units` | `string` | `"lockstep"` | `"lockstep"` cuts one shared repository release; `"independent"` enables per-package releases via `--package <NAME>` (ADR-0017 Phase 3). |
| `tag_template` | `string` | `None` | Optional tag format for `release_units = "independent"` requiring `{package}` and `{version}` placeholders (default `"{package}-{tag_prefix}{version}"`). |

## `[version]`

| Table | Key | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `[version]` | `strategy` | `string` | `"manual"` | `"plugin"` routes version computation to a `versioning.v1` plugin. `"manual"` and `"conventional"` are accepted and have no effect, so the bump level comes from the CLI argument; 1.0.0 removed the rows that warned about them, so neither warns any more ([removed keys](configuration.md#removed-in-100)). |
| `[version]` | `plugin` | `string` | `None` | With `strategy = "plugin"`, names the `versioning.v1` plugin; omit it when exactly one declares that capability. |
| `[version]` | `current_source` | `string` | `None` | Path to primary manifest. If omitted, first `[[manifest]]` is used. |

---

## `[[manifest]]`

Declares one target file to update. Multiple `[[manifest]]` blocks can be specified.

| Key | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `path` | `string` | Unless `glob` | Path to one manifest file relative to `cutver.toml`. Mutually exclusive with `glob`. |
| `glob` | `string` | Unless `path` | Workspace-relative glob (`**`, `*`, `?`) expanding deterministically. Explicit `path` entries override matching globs. Cannot set `primary`, `package`, or `kind = "template"`. |
| `package` | `string` | No | Optional package identity used to group changelog sections. Must be unique across manifests and may not contain whitespace or path separators. |
| `kind` | `string` | Yes | Parser kind: `"cargo-package"`, `"go-module"`, `"json"`, `"pyproject"`, `"gradle"`, `"regex"`, `"plugin"`, or `"template"`. |
| `primary` | `bool` | No | When `true`, designates this manifest as primary source of truth. |
| `versioning` | `string` | No | Overrides `[workspace] versioning` (`"lockstep"` or `"independent"`). Disallowed as `"independent"` on the primary source or template sinks. |
| `changelog` | `string` | No | Optional per-package changelog path used when releasing this package independently (`--package <NAME>`). |
| `field` | `string` | For `json` | Dotted field path to version string (e.g. `"version"`). Required for `json`. |
| `table` | `string` | No | For `pyproject`: TOML table holding the version (`"project"` for PEP 621, `"tool.poetry"` for Poetry). Auto-detected when omitted. |
| `version_name_field` | `string` | For `gradle` | Field name updated to target SemVer string. Required for `gradle`. |
| `version_code_field` | `string` | For `gradle` | Integer field name incremented on every bump. Required for `gradle`. |
| `pattern` | `string` | For `regex` | Regular expression capturing the version substring. |
| `replacement` | `string` | For `regex` | Replacement template string; `{{version}}` is substituted. |
| `plugin` | `string` | No | For `kind = "plugin"` only: names the `manifest.v1` plugin to use. When omitted, `cutver` matches the declared path against the plugins' `manifest_match` globs. Requires a plugin-enabled build. |

---

## `[[artifact]]`

Declares files a release must produce. `publish` verifies every entry after validation and before the tag; `plan` reports the count it observes and never blocks. Checksums and the target matrix are not implemented: an entry checks that the files exist, not what their bytes hash to.

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `glob` | `string` | Required | Workspace-relative glob (`**`, `*`, `?`); it may not escape the workspace. |
| `at_least` | `integer` | `1` | Fewest files the glob must match. |
| `description` | `string` | `None` | Only used in messages. |

---

## `[gates]`

The attestation channel. `cutver gate attest` writes one JSON object per gate into `dir`, `cutver release publish` refuses a release whose required gate is missing, failed or recorded for another commit, and `cutver release plan --json` reports each gate's state. `require` is enforced, not just reported: a gate listed there must attest the release commit whether or not `--require-gate` repeats it on the command line. A `dir` naming the workspace root or walking upwards is refused, because the directory is exempt from the clean-tree guard exactly like a `--notes-file` — an input to the command, not a change in the tree. Attestations are data, not trust: `cutver` records and reads them, signs nothing and talks to no network, so an attestation is only as trustworthy as the machine that wrote it, and a forged file is a valid attestation to this tool. [`cutver gate`](../reference/cli.md#cutver-gate) edits `require` without disturbing the rest of the file, and [Wiring gates into a release](../guides/gates.md) takes a project from one declared gate to a green release.

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `dir` | `string` | `".cutver/attestations"` | Workspace-relative directory holding one JSON object per gate. |
| `require` | `list<string>` | `[]` | Gates `publish` requires and `cutver release plan --json` reports, in this order. Names are file-safe: letters, digits, `-`, `_` and an inner `.`. |

## `[changelog]`

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `path` | `string` | `None` | Changelog file to update, or to create when it is absent: a declared path that does not exist yet is a normal state, and the absence is recorded so a rollback removes the file the run created. Without it, no changelog is rendered. |
| `format` | `string` | `"keep-a-changelog"` | `"keep-a-changelog"` renders with the built-in renderer; `"plugin"` dispatches a `changelog.v1` plugin instead. |
| `plugin` | `string` | `None` | With `format = "plugin"`, names the plugin to use. Omit it when exactly one declares `changelog.v1`. |
| `mode` | `string` | `"conventional"` | `"conventional"` groups entries by commit type. A template is used whenever `template` or `template_file` is set, or when `mode = "template"`. |
| `template_file` | `string` | `None` | Template file, used when set and `template` is unset; when both are set, `template` wins and this is ignored. A template is used whenever either is set, or when `mode = "template"`; with `mode = "template"` and neither set, `entry_template` is rendered. |
| `entry_template` | `string` | `""` | Entry rendered when `mode = "template"` and neither `template` nor `template_file` is set. |
| `template` | `string` | `None` | Inline MiniJinja template string; takes precedence over `template_file`. |
| `full_template` | `bool` | `false` | When `true`, the template controls the release heading instead of the default prefix. |
| `header_template` | `string` | `None` | MiniJinja template evaluated for the release heading. |
| `include_scopes` | `bool` | `true` | Prefix changelog entries with `**scope**:`. |
| `fallback_entry` | `string` | `"Maintenance and updates."` | Bullet rendered when no commits match a category. |
| `ignore_release_commits` | `bool` | `true` | Exclude self-referential release commits from the changelog. |
| `ignore_scopes` | `list<string>` | `[]` | Exclude commits whose scope matches one of these values. |
| `new_contributors` | `bool` | `false` | Emit a Level 3 `### New Contributors` section listing first-time authors when non-empty. |

Alongside the per-category strings, a template receives `sections`: the release already grouped, in canonical order, so a template can render headings without grouping the flat commit list itself. The remaining variables are listed in [Customizing Release Templates](../templates/release-notes.md).

| Key | Type | Description |
| :--- | :--- | :--- |
| `section.heading` | `string` | Section heading, for example `"✨ Features"` or `"🛠️ Maintenance"`. |
| `section.entries` | `list<commit>` | Commits under that heading, with the same fields `commits` entries carry. |
| `section.is_breaking` | `bool` | `true` only for the breaking section, which holds every breaking entry and no other section holds one. |

A section left with no entries is omitted, so a loop never renders an empty heading. With no commits at all, `sections` is empty and `all_changes` keeps rendering `fallback_entry`.

## `[release_notes]`

Where the notes for a tag live, and the floor above which [`cutver doctor --check-notes`](cli-tools.md#cutver-doctor) holds every published tag accountable: a tag in scope needs a non-blank `<tag>.md` in `dir`, and every breaking commit of its range that can reach a consumer named in that file as `#<PR>` or by its 7-character short hash. `dir` must stay confined inside the repository root (no leading separator, drive, or `..`) and an unparseable `since` is rejected when loading `cutver.toml` (ADR-0014). When declared, `bump`, `publish`, and `release notes-sync` read `<dir>/<tag>.md` as the single release-body source. The check reads only Git and disk — the local tag list, the range `<previous tag>..<tag>`, the file itself — so it answers offline.

Declaring this table is also what turns the gate on inside the release itself: `cutver release bump` applies the same
two rules to the tag it is about to cut, using `<previous tag>..HEAD` as the range, and refuses before its
`[preflight]` commands, its hooks and any write — on a `--dry-run` too, which spawns nothing. A
`cutver.toml` with no `[release_notes]` table gates nothing, so an existing project keeps bumping unchanged
until it opts in.

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `dir` | `string` | `".github/releases"` | Directory holding one `<tag>.md` per release, relative to the directory of `cutver.toml`. |
| `since` | `string` | `None` | Adoption floor as a tag-shaped version (`0.20.0`, or `v0.20.0`: the marker is read through [`[git]`](#preflight-git-hooks--publish) `tag_prefix`). A tag strictly older than the floor is history, not debt. Absent means every tag is in scope. |

Adopting the gate on an existing repository means writing one file per release, so `since` is what makes that transition possible: set it to the first tag whose notes exist and every older tag is out of scope, while every tag at or above it is enforced.

## `[preflight]`, `[git]`, `[hooks]`, & `[publish]`

| Table | Key | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `[preflight]` | `default_timeout` | `integer` | `None` | Optional timeout in seconds applied to steps without their own. `cutver config init` does not scaffold this table: a project that declares steps adds it then, and omitting it leaves every step unbounded. |
| `[preflight]` | `<step_name>` | `string \| table` | `None` | Command string or `{ command = "...", timeout = <sec> }`. |
| `[git]` | `tag_prefix` | `string` | `"v"` | Tag prefix (e.g. `"v"` -> `v1.2.0`). |
| `[git]` | `floating_major_tag` | `bool` | `false` | Maintain the floating major tag (e.g. `v1`) on stable releases only: a prerelease publishes exactly its own version, so `v1` is never moved onto `1.2.0-alpha.1` (ADR-0005). |
| `[git]` | `commit_message` | `string` | `"chore(release): v{version}"` | Release commit message template. |
| `[git]` | `require_clean_tree` | `bool` | `true` | Abort if uncommitted changes exist. |
| `[git]` | `require_branch` | `string` | `None` | Single branch name allowed to cut releases. The type is `Option<String>` (`crates/cutver-core/src/config/types.rs:257`); there is no list form. |
| `[hooks]` | `pre_bump` | `string` | `None` | Shell command executed before manifest edits. Aborts the release cleanly on non-zero exit. Bounded by `default_timeout`. |
| `[hooks]` | `post_bump` | `string` | `None` | Shell command executed after manifest edits, before git staging. Bounded by `default_timeout`. A `cargo-package` project needs one, because `Cargo.lock` records the package version while `[git] require_clean_tree` demands a clean tree: a bump that rewrites the manifests alone leaves the lockfile stale, and the next release is refused over the tree the last one dirtied. `cutver config init` writes `post_bump = "cargo check --workspace"` when it detects Rust, and writes no hook for any other ecosystem, because no other language's lockfile command is cutver's to name. |
| `[hooks]` | `default_timeout` | `integer` | `None` | Optional timeout in seconds applied to both hooks, the same unit and the same opt-in default as `[preflight] default_timeout` and `[publish] default_timeout`; `0` is rejected. A hook that outlives it is killed together with its child processes and the release fails with an error naming the hook, its command and the limit. The rollback restores the manifest and changelog files cutver wrote — `pre_bump` fails before anything is written, `post_bump` fails before the release commit — but a file the hook itself created is left on disk, because it is not cutver's to delete. Without the key a hook is never killed, which is the pre-existing behavior. |
| `[publish]` | `push` | `bool` | `false` | When `true`, pushes `refs/heads/<branch>` when the release commit is created, then `refs/tags/<release tag>`, then the floating major tag (when `[git] floating_major_tag` is enabled and the release is stable) — one `git push origin <ref>` per ref, in that order. A single-phase `cutver release bump` sends all three in one run; `bump --defer-publish` stops after the branch push and `cutver release publish` sends the two tag pushes. No push carries `--tags`, so a rejected tag cannot roll the branch update back. |
| `[publish]` | `commands` | `list<string>` | `[]` | Shell commands executed after the release tag exists: in the closing phase (`cutver release publish`) for a release cut in two phases, in the same run for a single-phase `cutver release bump`. |
| `[publish]` | `default_timeout` | `integer` | `None` | Optional timeout in seconds applied to each publish command. |

A hook runs in its own container — a process group on unix, a job object on Windows — which is what lets the timeout kill its whole tree in one kernel call instead of a walk (about 1 ms against the 89–397 ms `taskkill /F /T` took, #384). `[preflight]` steps and `[publish].commands` run in the same container and under the same rules: a host that refuses a Windows job object falls back to `taskkill /F /T`, which is a walk, and a hook, step or command that spawns with `CREATE_BREAKAWAY_FROM_JOB` is denied by Windows, because leaving the container is what the timeout promises cannot happen. An interactive Ctrl-C therefore reaches `cutver`, not the running hook: a hook that reads the terminal may end up in the background until the timeout or the release kills it, and a hook that prompts needs a terminal of its own.

---

## `[needs.<phase>]`

Declares what a release phase needs. The phase set is closed — `bump`, `push` and `publish` — and so
is each table's key set, because a declaration nothing reads is worse than no declaration at all.

**An unmet need is enforced.** The phase refuses before its first irreversible step — `bump` before the
release commit, `push` before the branch or the release tag reaches the remote, `publish` before the
tag — in one verdict naming the phase, the kind, the spelling the document wrote, `cutver.toml` and the
remedy (`crates/cutver-core/src/bump/exec/needs.rs`). Each command refuses only for the phases it really
runs: `cutver release bump` answers `bump` and, when `[publish] push = true`, `push`; `bump --defer-publish`
does not answer for the `publish` phase it leaves to `cutver release publish`, which answers `push` and
`publish` itself. A `--dry-run` commits, tags and pushes nothing, so it refuses nothing new, and
`cutver release plan` reports an unmet need as a blocker while still exiting `0`.

`cutver doctor` prints one row per need and `doctor --json` carries them under `needs`. The
`plan --json` document advertises the same array, so a CI job preflights a phase without running it.
With no `[needs]` table the release commands keep their output, refusal and exit code byte for byte,
`plan --json` carries no `needs` key and `doctor` prints no row and carries an empty array. A
declaration this host meets changes no release either, and both surfaces report it as `applied`.

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `env` | `list<string>` | `[]` | Variables the phase needs, in declaration order. A need is `applied` when the variable is present **and non-blank**: a CI secret nobody populated arrives as `""`, a value that is only whitespace is the same nothing, and calling either present would send the release to a registry with nothing to authenticate with. |
| `path` | `list<string>` | `[]` | Files the phase needs, in declaration order. A leading `~` expands to the home directory and a relative path resolves against the directory of `cutver.toml`; a need is `applied` when the file exists and is readable. |

Each reported need carries `phase`, `kind` (`env` or `path`), `name` and `status` (`applied` or
`unmet`), ordered by the phase set above, `env` before `path`, then declaration order. `name` is the
spelling the document wrote, never a resolved path: a diagnosis reports declarations, and a reader has
to be able to find the line again.

**No `network` key, deliberately.** A network probe needs an HTTP client, which the lean build does
not carry, so declaring one would be a promise nothing verifies — exactly the lie this repository
refuses. `network` is refused like any other unknown key.

---

## `[plugins.<name>]`

Each plugin gets its own table, written by `cutver plugin add` rather than by hand. The keys
(`runtime`, `source`, `hash`, `command`, `capabilities`, `operations`, `lockfiles`, `events`,
`manifest_match`, `permissions`, `timeout_seconds`, `config`) and the two digest gates are
documented in the [plugin reference](plugins.md).

## `[plugins.<name>.config]`

A free-form table that belongs to the plugin, not to `cutver`: no host behavior depends on a key inside it, an unknown key there is not rejected the way one in the enclosing table is, and the host does not deliver it either — the invocation envelope carries no configuration, so `permissions.env` is the only route by which the *host* hands an entry's value over (`crates/cutver-core/src/plugin/driver/wasm.rs:198-200`, `crates/cutver-core/src/plugin/driver/process.rs::child_command`). What a plugin does with the table is the plugin's business, and the reference implementation reads it itself: `github-publish` loads `[plugins.github-publish.config]` from `cutver.toml` through its `filesystem` grant, which is how `config.draft` reaches it, and the host never observes that lookup. The loader parses the table (`crates/cutver-core/src/plugin/types.rs:186`) and `cutver plugin update` rewrites only `source` and `hash`, leaving this one untouched (`crates/cutver-core/src/plugin/manage/update.rs:1-6`): it is the only table in `cutver.toml` whose contents `cutver` neither validates nor reads. The reference implementation is `github-publish`, in this repository's own `cutver.toml`, which records why each key is there (`cutver.toml:84-94`):

```toml
[plugins.github-publish.config]
repository = "cutver/cutver"
draft = true
```

## Related Documentation

- [The Configuration Reference](configuration.md): discovery, precedence, the unknown-key rule and the full skeleton.
- [Language Manifests and Surgical Diff Guarantees](manifests.md): the editor behind each `kind`, and what it preserves.
- [Installing and Managing Plugins](plugins.md): the plugin tables' install flow, digest verification and cache location.
- [Customizing Release Templates](../templates/release-notes.md): the `[changelog]` template variables and filters.
