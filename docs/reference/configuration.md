# cutver.toml Configuration Reference

The canonical declarative configuration reference for `cutver`.

Release behavior is configured in `cutver.toml`, which discovery walks up to find rather than requiring at the repository root (§1); CLI flags (`--dry-run`, `--skip-preflight`) and the `CUTVER_PLUGIN_CACHE_DIR` environment variable change specific behaviours too.

---

## Configuration Discovery & Precedence

1. **Ancestor Directory Traversal**: When invoked without `--config`, `cutver` traverses parent directories looking for `cutver.toml`. It starts at the process working directory, or at the directory `--root <PATH>` names.
2. **Repository Boundary Stop**: Search terminates immediately upon reaching a `.git` directory or submodule boundary.
3. **CLI Override**: `-c <PATH>` or `--config <PATH>` overrides automatic discovery.
4. **Root-Relative Resolution**: All paths specified inside `cutver.toml` resolve relative to the directory containing `cutver.toml`.

### `--root <PATH>`

`--root <PATH>` is the global flag that names the directory traversal starts from, so a wrapper does not have to
`cd` into the repository it drives. Everything that reads the repository follows it: discovery, a relative
`--config` or `--path`, the manifests, `.git`, `init`'s target, `open`'s fallback and the changelog's git root. A
relative `PATH` resolves against the working directory, exactly as a relative `--config` does, and the walk itself
is unchanged — `--root` names where to start, not where the root is. Without it nothing changes.

Run from anywhere else, the invocation answers about the repository it names:

```bash
cutver doctor --root ../monorepo
```

Without the flag, that same command answers about the directory the shell stands in, and fails when no
`cutver.toml` sits above it.

One command takes a second directory, and the precedence is deliberate: `cutver config init` writes into `--path`
when that flag is given, so `--path` takes priority over `--root` — `--path` is the flag that names a
directory to write into, and a wrapper that passes `--root` on every command must not be able to redirect
an `init` away from the directory its caller named. `cutver config init --path ./pkg --root ../repo` initializes
`./pkg`; with `--path` absent, `--root` supplies the target, which is how a global wrapper reaches it at
all.

---

## The File `cutver config init` Writes

`cutver config init` writes the smallest configuration a first release needs — the detected `[[manifest]]`
entries, `[changelog]` and `[git]`'s release guards — and adds `[hooks] post_bump` when it detects
Rust. That hook is not decoration: `Cargo.lock` records the package version, so a bump that rewrites
the manifests alone leaves the lockfile stale, and `[git] require_clean_tree` then refuses the next
release over a tree the last one dirtied. `cargo check --workspace` refreshes the lockfile before the
commit, which is what keeps the two compatible. Every other table is added by writing it when a
project wants what it configures, so the scaffold is not a catalogue to uncomment:

```toml
# cutver.toml as `cutver config init` writes it (shape only; `[hooks]` in a Rust project)
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
[changelog]
path = "CHANGELOG.md"
[git]
tag_prefix = "v"
[hooks]
post_bump = "cargo check --workspace"
```

An omitted table is not an absent feature: it loads with its defaults, and the [configuration tables
reference](configuration-tables.md) is canonical for every key, its type and its default.

A complete file that the loader accepts and the test suite executes — three manifests, preflight steps,
hooks, artifacts, gates, declared needs and a publish command — is [the worked example cutver.toml](../../examples/cutver.toml).

---

## Unknown Keys

`cutver.toml` is not a permissive document: every unrecognised key is a hard
error naming the enclosing table and the offending key. This is deliberate — silently
ignored unknown keys once let a half-built `[workspace]` table look valid while the
documentation drifted from the loader.

```text
unknown configuration key 'mode' in [workspace] table in cutver.toml
```

Two key sets are open by design: `[preflight]`, where every key other than
`default_timeout` is a user-named step; and `[[manifest]]`, which accepts the union of
every `kind`'s keys, so a key annotated for one `kind` below (such as `pattern`) is accepted
on any manifest because `kind` selects the variant. An unknown key inside `[plugins.<name>]`
or its `permissions` sub-table is rejected the same way. `[needs]` is closed twice over: only
`bump`, `push` and `publish` are phases, and each phase accepts only `env` and `path`, so a typo in
either position is an error naming the spelling rather than a table nothing reads.

### Removed in 1.0.0

Six deprecated spellings were removed in 1.0.0, three releases after they shipped deprecated in
v0.22.0. They no longer load, and nothing about them warns: the loader refuses the document as an
unknown key — naming the spelling and the table it lives in — before anything else is read, so every
command that loads `cutver.toml` fails until the file is updated.

| Removed | What an upgrading file must do |
| :--- | :--- |
| `[version] source` | Write `current_source` instead: the same key under the name it always meant. |
| `[[manifest]] kind = "toml"` | Write `kind = "cargo-package"`. |
| `[[manifest]] kind = "pyproject-toml"` | Write `kind = "pyproject"`. |
| `[project] name` | Delete the line. The changelog's project name comes from the repository name (`crates/cutver-core/src/changelog/context/assemble.rs:195`), so no key replaces it. |
| `[project]` | Delete the table too: `name` was its only key, and `[project]` is not a table of `cutver.toml` any more. |
| `[version] strategy = "manual"` and `"conventional"` | Nothing, if the value is only there to be explicit: `strategy` is still a key and both values are still accepted (see below). |

```text
Error loading config: unknown configuration key 'source' in [version] table in cutver.toml
Error loading config: unknown configuration key 'name' in [project] table in cutver.toml
Error loading config: unknown top-level key 'project' in cutver.toml
Error loading config: failed to parse config file: TOML parse error at line 4, column 1
  |
4 | [[manifest]]
  | ^^^^^^^^^^^^
unknown variant `toml`, expected one of `json`, `cargo-package`, `gradle`, `regex`, `pyproject`, `plugin`, `template`
```

`strategy` survived the removal because it is a **key**, and the two rows that named its values were not:
`"plugin"` is the one value release code reads (`crates/cutver-core/src/bump/plan/resolve.rs:134`), so
declaring it routes version computation to a `versioning.v1` plugin. `"manual"` and `"conventional"` are
still accepted, still do nothing — the bump level comes from the command line — and, now that the rows
that named them are gone, they no longer warn.

**The channel stays, empty.** Nothing is deprecated in 1.0.0, so nothing warns: `cutver doctor --json`
still carries `warnings`, as an empty array, and stderr carries no `warning:` line and no `::warning::`
annotation. The channel is kept for the next rename, because Pillar IV.2 of [the
contract](../../CONTRACT.md#2-configuration-backward-compatibility) requires a deprecation to say what
replaces it and which release removes it, and a 1.0.0 carrying a row for a spelling it does not remove
would be the same false sentence in the other direction. A key that was never valid is not deprecated
either: it fails closed with the same sentence (see above), so a typo never hides behind a warning.

---

## Plugin Filesystem Grants

A `[plugins.<name>.permissions] filesystem` entry is a capability, not a hint. Each entry is resolved
against the workspace root when `cutver.toml` loads — forward-slashed, without the Windows verbatim
prefix, lexically normalized — and a grant whose *real* directory falls outside the workspace is a
load error that names the directory it reached, before anything is mounted:

```text
plugin 'probe' grants filesystem entry '../outside', which resolves to '/tmp/outside' — outside the workspace root '/tmp/repo'.
  A sandboxed plugin may only reach the workspace: declare a path inside it, or drop the grant.
```

Resolution keeps all three values, and `cutver doctor` prints one row per grant: the spelling the
document declared, the guest path the plugin mounts and the canonical host directory behind it, plus
the plugin name and its capability set. A grant naming a directory that does not exist yet has no
canonical host path, and the row says so instead of guessing. `cutver doctor --json` carries the same
three values per grant under `plugins[].grants[]` (`declared`, `resolved`, `canonical`, and `location`:
`inside`, `outside` or `unresolved`), so a pipeline can report what a sandbox really opened without
scraping the dashboard.

---

## Configuration Tables

The tables are indexed here and specified in the [configuration tables reference](configuration-tables.md), which is canonical for every key, its type and its default:

- [`[version]`](configuration-tables.md#version): where the current version is read, and the versioning plugin that computes it.
- [`[[manifest]]`](configuration-tables.md#manifest): every file a release edits, and how each format is parsed.
- [`[[artifact]]`](configuration-tables.md#artifact): the files a release must produce before the tag.
- [`[gates]`](configuration-tables.md#gates): the attestation channel and the gates `publish` requires.
- [`[changelog]`](configuration-tables.md#changelog): the changelog path, how entries are grouped, and templates.
- [`[release_notes]`](configuration-tables.md#release_notes): where each tag's notes file lives, and the floor above which every tag needs one.
- [`[needs.<phase>]`](configuration-tables.md#needsphase): what `bump`, `push` and `publish` each need, when each phase refuses for an unmet one, and where `doctor` and `plan --json` report it.
- [`[preflight]`, `[git]`, `[hooks]` and `[publish]`](configuration-tables.md): commands, git guards, hook timeouts and push order.
- [`[plugins.<name>]`](configuration-tables.md): one table per installed plugin, and the `config` table the plugin owns.

---

## Related Documentation

- [Language Manifests and Surgical Diff Guarantees](manifests.md): In-depth formatting and AST preservation guarantees.
- [CLI Commands and Exit Codes](cli.md): CLI command arguments, flags, and exit codes.
- [Installing and Managing Plugins](plugins.md): The `[plugins.<name>]` table, install flow, digest verification, and cache location.
- [Customizing Release Templates](../templates/release-notes.md): ReleaseContext variables, filters, and templates.
