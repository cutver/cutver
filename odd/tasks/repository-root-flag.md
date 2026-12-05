# `--root <PATH>` — the repository stops being ambient

Issue #346, block 3 (the transaction is complete), phase 6 of #326, gap 9. The handoff that names this work is
`odd/tasks/v1-issue-346-remaining.md` ("The next task — `--root <PATH>`"); issue #326 gap 8 stays open and stays a
decision, so this document covers gap 9 only.

Branch `feat/root-flag`, cut from `ded054a`.

## Specs

**S1.** "One global flag, and no behaviour change when it is absent: the invocation resolves the repository root from
the flag instead of the process working directory, and everything that reads `cutver.toml`, the manifests or `.git`
follows." (`odd/tasks/v1-issue-346-remaining.md`, "The next task — `--root <PATH>`")

**S2.** The flag is "in the global block that already holds `--config`, `--ci` and `--verbose` (`:10-22`)" — that is,
`src/cli/args/commands.rs`'s `struct Cli`, `global = true`, so it is accepted before or after the subcommand name.
`src/cli/path.rs` and `docs/reference/cli.md`'s `## Global Options` name it `--root <PATH>`; the short name is not
used and stays free.

**S3.** `docs/reference/cli.md` gains "one row under `## Global Options` (`:31`), and one worked example that runs from
elsewhere", and `tests/cli_reference_parity.rs` stays green: a flag with no reference row fails that suite for free.

**S4.** "The new test that can runs the binary with `--root <tmp>` from a working directory that holds no
`cutver.toml`, and asserts the command succeeds against the repository the flag names" — the shape `tests/e2e_*`
already uses for *No inherited ambient state* (`CONTRACT.md`, Pillar IV.7). It also asserts the same command *without*
the flag, from that same directory, fails on discovery, so the flag is what made the difference.

**S5.** A relative `--root` resolves against the process working directory, exactly as a relative `--config` does
today (`src/cli/runner/loading.rs:84-90`); the discovery walk itself does not change: up for `cutver.toml`, stop at
`.git` (`crates/cutver-core/src/config/discovery.rs:100-115`). `--root` substitutes the *starting directory* of that
walk; it does not assert that the named directory is the root.

**S6.** Without the flag, an unreadable working directory keeps the per-command failure text and code it prints today
(`src/cli/runner/loading.rs:68`, `:113`, `src/cli/runner/open.rs:36`). The root is therefore resolved per command by
one helper that answers `current_dir()` when no flag was given, never once at dispatch: resolving at dispatch would
collapse three command-specific messages and codes into one.

**S7.** The root reaches the surfaces that read it, in this invocation: `--config`'s relative resolution, config
discovery and the config path `gate add/remove` and `plugin remove/update` edit, `init`'s default target directory,
`open`'s fallback root, the changelog's git root, and every `load_config` caller (`doctor`, `bump`, `plan`, `publish`,
`attest`, `gate`, `plugin`).

**S8.** A changelog plugin render advertises the root the invocation resolved, not the process working directory.
Today `crates/cutver-core/src/changelog/render/body.rs:96-104` fills `root_dir` from `std::env::current_dir()`, while
the sandbox mounts come from `Config::root_dir`; with `--root` the two would name different directories. The change is
additive on the published engine surface: `render_body_with_plugin` keeps its signature and delegates to a new
`render_body_with_plugin_at` that takes the root.

## Tasks

| ID | Specs | Route | Commit |
| :--- | :--- | :--- | :--- |
| T1 — the flag, the resolution helper, the threading, the reference row and the e2e suite | S1-S7 | inline | see Log |
| T2 — the plugin render request advertises the resolved root | S8 | inline | see Log |
| T3 — differential check over the shared loader, then the full gate | S1, S6 | inline + `gentle-ai-verify` | evidence in Log |

## Log

**L1 — the user's request, verbatim.** «vamos con lo que sigue» (after clearing the session), read against the handoff
the previous session left in the tree.

**L2 — where the specification came from.** `odd/tasks/v1-issue-346-remaining.md` names this as the one next task and
says "nothing in it is undecided". S1-S4 and S6/S7 are that document's own sentences or their direct consequence; S8
came from the map (below) and is an implementation obligation the handoff did not spell out.

**L3 — the map, and the four decisions it settled.** A `gentle-ai-explore` pass enumerated every process-cwd →
directory derivation in `src/` and `crates/`, every caller of the loader entry points, and the pin status of the
symbols. It established: (a) the loader entry points are crate-internal (`src/cli.rs:10` is `mod runner;`, and
`src/lib.rs` forwards only `cutver_core::config`), so threading a parameter through them changes no published path;
(b) no test asserts the "unable to determine current directory" strings, but S6 keeps them anyway; (c) `render_body` is
pinned by `tests/changelog_sentinel.rs:13` by import only, so `render_body_with_plugin` must not change signature;
(d) `init --path` is defaulted in `crates/cutver-core/src/init/scaffold/runner.rs:89-97`, not in the CLI, so `--root`
feeds it as the target when `--path` is absent.
