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
| T1 — the flag, the resolution helper, the threading, the reference row and the e2e suite | S1-S7 | inline | `34746a2` |
| T2 — the plugin render request advertises the resolved root | S8 | inline | `7b84f5a` |
| T3 — differential check over the shared loader, then the full gate | S1, S6 | inline + `gentle-ai-verify` | `a3d0597` |

Risk: item 3 — `src/cli/runner/loading.rs` and the changelog renderer are shared by every command that loads a
configuration (`doctor`, `bump`, `plan`, `publish`, `attest`, `gate`, `plugin`, `changelog`, `open`, `init`), and this
request named none of them as changing behaviour. Hence T3: one differential check against the base commit over that
set, and one independent verification.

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

**L4 — T1 delivered, and the ceiling moved one document.** `34746a2`. The RED was observed first: `tests/root_flag.rs
ran 3/3 red on `error: unexpected argument '--root' found`, and green after the threading, from a process standing in
a directory that holds no `cutver.toml`. S3's assumption about the reference did not survive: `docs/reference/cli.md`
was at exactly 200 lines, so the row and the worked example moved to the page that owns discovery
(`docs/reference/configuration.md`, 148 → 165 lines), and `cli.md` kept its line count by naming the flag in the
sentence that introduces `## Global Options`. That is the layout decision `tests/cli_reference_parity.rs` says is not
the contract — that the flag is documented somewhere in `docs/reference/**` is.

**L5 — T2 delivered, and where its proof stops.** `7b84f5a`. The RED was a compile error (`unresolved import
render_body_with_plugin_at`), then green: the engine test has the mock driver record the `root_dir` of the request it
receives and asserts the named root through the new entry point and the process directory through the unchanged one.
What that does not cover, said plainly: the one-line call site in `crates/cutver-core/src/bump/exec/changelog.rs`
passes `Config::root_dir`, and the same value is what the driver mounts; the CLI-level proof of a plugin render is
`tests/changelog_plugin.rs`, which is `#![cfg(unix)]` and therefore ran 0 tests on this Windows host. Its behaviour is
unchanged by this slice (same body, same exit code), so nothing about it was claimed as verified here.

**L6 — the independent verification found two blockers, and both were real.** `a3d0597`. Before the gate, a
`gentle-ai-verify` pass over `ded054a..7b84f5a` judged every spec and reported: (B1) a relative `--config` had lost
the absolute spelling it always published, because `resolve_input` answered the raw path when no root was named where
the baseline `absolute_config_path` joined the working directory — visible in `gate add --json`'s `path` field, so a
machine contract key, and it falsified S1 and the "without it nothing changes" sentence of the reference; (B2) three
readers bypassed the CLI loader (`changelog_context::optional_config`, `resolve_changelog_path`'s override branch and
`open`), so `--root R --config cutver.toml` worked for `doctor`, `gate`, `plugin`, `bump` and `plan` and failed for
`changelog latest|show` and `open` — S7 was met for most of the invocation and false for the rest; (F3)
`init --path X --root Y` prefers `--path` silently. B1 and B2 were regressions this slice introduced, not pre-existing
defects, and the differential check could not have caught either: it compared 15 commands with no root and one with
none, and no comparison passed a relative `--config` alongside a root.

Fixed in `a3d0597`, with the two regression tests the verifier handed over now living in `tests/root_flag.rs` (they
fail on `7b84f5a` and pass here). F3 keeps its behaviour on purpose — a wrapper that passes `--root` globally must keep
working — and is documented in the `-p <DIR>` row of `docs/reference/cli.md` and in the reference's `--root` section
instead of becoming an error.

The same commit paid three source-line-budget failures the full suite caught: `src/cli/args/commands.rs` (402, ceiling
400), `src/cli/runner/changelog.rs` (419) and `crates/cutver-core/src/changelog/render/tests.rs` (839, allowlisted cap
755). The global flags moved verbatim into a flattened `GlobalArgs` in `src/cli/args/global.rs` (31 lines, same command
line and help text), `execute_changelog_output` moved to `src/cli/runner/changelog/output.rs` (72), and the S8 proof
moved to `crates/cutver-core/src/changelog/render/root_tests.rs` (124), leaving the allowlisted file byte-identical to
its pre-slice content. No allowlist entry was touched or raised.

**L7 — T3's two gates, and what remains unverified.** The differential check ran first: base `ded054a` built in a
`mktemp -d` worktree with its own target directory, then fifteen command shapes twice — once from the repository and
once from its subdirectory — compared on exit code, stdout and stderr. **30 comparisons, 0 different.** Two shapes
exited `1` on both binaries (`bump patch --dry-run` and `init --update --dry-run` from the subdirectory); identical
failures are identical behaviour, which is what the check asserts. The independent verification then found B1, B2 and
F3, all handled in `a3d0597` and in L6. The final gate on `a3d0597` is `cargo test --all-features`: **exit 0, 88
suites green, 0 failures.**

What this slice does not prove, stated rather than implied: `tests/changelog_plugin.rs` is `#![cfg(unix)]`, so the
CLI-level plugin-render chain ran 0 tests on this Windows host and S8 is verified at the engine seam only; S6's
unreadable-working-directory branch cannot be reached on any host here (the strings are unchanged and no test asserts
them); and the Linux and macOS legs of CI have not run this branch yet.
