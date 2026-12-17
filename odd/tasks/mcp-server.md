# cutver-mcp

Issue #324. The design is `docs/adr/0010-expose-cutver-through-a-sibling-mcp-binary.md` (accepted);
this document is the work plan and the place a worker is sent.

## Specs

- **S1** — (issue #324, verbatim) "It is an adapter, never a plugin and never a subcommand. `cutver-mcp`
  drives the installed `cutver` binary through the existing machine contract (`--json` / `--report`). It
  links nothing and reimplements nothing."
- **S2** — (issue #324, verbatim) "Every mutating tool requires explicit human authorization,
  structurally — not as a flag the model can set on itself."
- **S3** — (issue #324, verbatim) "It costs the lean build nothing, and therefore ships in *both*
  variants."
- **S4** — Authorization is the type-state `Planned -> Authorized -> Applied` (CONTRACT.md Pillar V.5). The o
  transition into `Authorized` is a nonce minted from a human's answer to an
  `elicitation/create` request that rendered the plan. It is bound to the tool, the plan digest, the
  canonical root and an expiry, and it is single-use. Mutating tools take no token parameter: there is
  nothing for a model to fill in.
- **S4a** — The plan a human authorizes is `release plan --json`, which is where the rendered changelog
  entry lives (`notes`, always present) and which declares itself `read_only: true`. `bump --json`'s
  plan keys are the record of what an apply wrote, and a consumer reads them to compare plan against
  result; they are not the authorization source, because the entry's text exists only in the plan.
  Verified: `machine-contract-surfaces.md:99-118` and `crates/cutver-core/src/bump/plan/document.rs`.
- **S4b** — The two documents name the same things the same way. `bump --json` carries `manifests[]`
  with `{path, from, to}`, `changelog_path` and `commit_message`, matching `plan --json`'s
  `manifests[]` and its `changelog.path`; a key that holds a path is not called `changelog`, because
  in the sibling document `notes` is the entry and `changelog` is an object.
- **S5** — A client without elicitation gets a typed refusal for every mutating tool, naming the missing
  capability. No fallback to a flag, an environment variable, or a token in the arguments.
- **S6** — The server never changes directory. Every call names a root, canonicalized once; one lock per
  root means a second mutating call on the same repository answers *busy* (Pillar I.3) instead of
  queueing, while two repositories run in parallel.
- **S7** — In a `--json` invocation no child inherits the CLI's stdout. A hook or a `[publish]` command
  that writes to the inherited stdout would corrupt the protocol stream, so its output is captured or
  sent to stderr. The same applies to `--notes-file -`, which cannot be allowed to read a server's stdin.
- **S8** — The tool surface is the command tree, one command to one tool, with read-only and mutating
  separated and no `cutver-<name>` external subcommand exposed (it escapes the contract). `repo open`
  is exposed only as the URL it would open.
- **S9** — Zero ambient authority: no environment forwarded beyond the server's own, no credential read,
  no secret in a tool result or an error (Pillar VI.2). Every refusal is the CLI's own typed error,
  passed through unchanged.
- **S10** — Version skew is reported, not guessed: `initialize` names the server version and the
  `cutver --version` it drives, and a contract it cannot parse is a typed failure.
- **S11** — Protocol conformance is written down and tested: the module comment lists what is
  implemented and what is not (HTTP transport, prompts, sampling, logging, batching), and a test asserts
  an unsupported method answers the protocol's own error code rather than ignoring it.
- **S12** — Each prerequisite below is its own commit and pull request (`CONTRACT.md` IV.4), tests and
  docs alongside, and the server does not merge before them.

## Prerequisites, re-verified at `d518732` (not copied from the issue)

The issue's list was written against an earlier `main`. Checked against the tree as it is:

- **P1 — closed (`4d737dc`, #497).** `bump --dry-run --json` now carries `manifests[]` with
  `{path, from, to}`, `changelog_path` and `commit_message` (S4b: matching `plan --json`). The
  authorization source stays `release plan --json` (S4a).
- **P2 — closed (`61de783`, #507).** `--json` commands divert child stdout to stderr (`ChildStdout::Stderr`), and `release publish --json` refuses `--notes-file -` (`tests/machine_stdio_isolation.rs`).
- **P3 — closed (`923ee10`, #508).** `tests/engine_surface.rs` now classifies `Layer::{Cli, Mcp, Engine}`, enforces
  that `Layer::Mcp` links neither `cutver-core`, `crate::cli`, nor `clap` (ADR-0010 Decision #1),
  and keeps the `clap` failure message truthful.
- **P4 — closed.** `release.yml` builds and packages `cutver-mcp` beside `cutver` in every platform archive
  (covered by `SHA256SUMS`), `Containerfile` copies `/usr/local/bin/cutver-mcp` beside `cutver`, and
  `.github/scripts/release-smoke/run-plugins.sh` smokes the packaged `cutver-mcp` `initialize` handshake.
- **P5 — closed.** `doctor --json` exists (`src/cli/args/commands.rs:105`), and the failure envelope,
  `schemaVersion` and the exit-code table are pinned (`tests/schema_compat.rs`,
  `machine_error_contract.rs`). Do not re-do them.
- **P6 — closed (`e163f43`, #509).** `doctor` explicitly declares in its MCP tool description and `openWorldHint: true` annotation that it may invoke configured manifest plugins to read declared versions.

## Tasks

- **T1 — done (`4d737dc`, #497)** — P1: the plan in `bump --dry-run --json` as `manifests[]`
  (`{path, from, to}`), `changelog_path` and `commit_message`, additive keys only, with the surface tests
  and the docs (`docs/internals/machine-contract.md`, `docs/reference/cli.md`). No server code. The
  authorization source stays `release plan --json` per S4a.
- **T2 — done (`61de783`, #507)** — P2/S7: no inherited stdout in `--json`, and `--notes-file -` refused in
  `release publish --json`. Verified for chatty hooks and chatty `[publish]` commands (`tests/machine_stdio_isolation.rs`).
- **T3 — done (`923ee10`, #508)** — P3: the engine-surface predicate names the MCP layer (`Layer::{Cli, Mcp, Engine}`),
  pins that the MCP layer links neither `cutver-core`, `crate::cli`, nor `clap`, and keeps the test's
  message true.
- **T4 — done (`e163f43`, #509)** — The server: `crates/cutver-mcp` binary target, in-house JSON-RPC 2.0 framing
  over stdio (zero new external crates), `initialize`, `tools/list`, `tools/call`, `resources/list|read`,
  error mapping to `{code, exitCode, message}`, S11 conformance comment, and all 9 read-only tools.
- **T5 — done (`cc08a03`, #510)** — S2/S4/S4a/S5: `Planned -> Authorized -> Applied` authorization type-state, bidirectional
  `elicitation/create` over stdio, bound single-use expiring nonce ledger, and all 10 mutating tools
  (`release_bump`, `release_publish`, `config_init`, `gate_attest`, `gate_add`, `gate_remove`,
  `plugin_add`, `plugin_update`, `plugin_remove`, `plugin_restore`) with adversarial E2E tests.
- **T6 — done (`51b8bdd`, #511)** — S6: per-root non-blocking lock table (`RootLocks` + `RootGuard`) and concurrent scoped
  `tools/call` dispatch over stdio (`ElicitationHub`), answering `busy` immediately on same-root
  contention while distinct roots run in parallel (`crates/cutver-mcp/tests/root_locking.rs`).
- **T7 — done (`d4cf710`, #512)** — P4: `cutver-mcp` built and packaged beside `cutver` in all platform release archives
  (`SHA256SUMS`), Homebrew formula, and the OCI image (`Containerfile`), smoked by `run-plugins.sh` and
  pinned by `tests/release_pipeline_contract.rs` and `tests/container_build_inputs.rs`; `lean_dependency_graph`
  passes unchanged.
- **T8 — done** — Documentation: `docs/integrations/mcp.md`, `docs/reference/mcp-tools.md` (with one row
  per tool pinned by `crates/cutver-mcp/tests/protocol_and_tools.rs` and excluded commands recorded),
  links from `README.md`, `docs/guides/installation.md`, and `docs/integrations/agent-skills.md`, and
  ADR-0010 moved from *proposed* to *accepted*.
- **T9 — done** — End-to-end binary proof (`crates/cutver-mcp/tests/e2e_release_cut.rs`): spawns the real
  `cutver-mcp` binary over OS stdin/stdout driving `cutver` on a fixture repo with a local bare remote,
  approves every `elicitation/create` prompt, and asserts the annotated local + remote tag, changelog
  entry, `.cutver/attestations/smoke.json`, `gate_list`, `doctor --check-changelog`, host JSON envelopes,
  and clean process exit (`Closes #324`).

## Tool surface

Read-only: `release_plan`, `doctor`, `changelog_latest`, `changelog_show`, `gate_list`, `plugin_list`,
`plugin_info`, `plugin_search`, `repo_url`.

Mutating (authorized per S4): `release_bump`, `release_publish`, `config_init`, `gate_attest`,
`gate_add`, `gate_remove`, `plugin_add`, `plugin_update`, `plugin_remove`, `plugin_restore`.

Not exposed, with the reason recorded in the tool reference: `repo open` and `changelog open` (they
launch a browser; only the URL is a tool), and every `cutver-<name>` external subcommand.

## Decisions (resolved by owner)

- **D1 — decided (in-house):** Dependency-free newline-delimited JSON-RPC 2.0 over stdio (`serde` + `serde_json` only, zero new crates in `Cargo.lock`).
- **D2 — decided (elicitation-only):** Fail-closed authorization via `elicitation/create` (`capabilities.elicitation` required; no flag, env var, or token fallback).
- **D3 — decided (incremental):** Read-only server landed in T4 (`#509`); mutating tools and elicitation land in T5.

## Log

- **L1** (owner, verbatim) — "deja todo preparado para trabajar el mcp y de como lo vamos a diseñar"
- **L2** (prior sequencing, verbatim from the tree) — `odd/tasks/ecosystem-gates.md:109-110`: "`#324` is
  sequenced after S1 on purpose: an MCP is an adapter over the CLI contract, and this cycle showed what
  happens when a consumer is built on an API that moves without a gate." S1 landed as #493, S7 as #495,
  so this document starts where that sequence ends.
- **L3** (the design) — `docs/adr/0010-expose-cutver-through-a-sibling-mcp-binary.md`, proposed: an
  adapter over the machine contract, a second binary, no protocol SDK, authorization as a type-state fed
  only by a human's elicitation answer, one lock per root.
- **L4** (measurement, correcting the issue) — the issue's prerequisite list is stale in two directions:
  `doctor --json`, the failure envelope, `schemaVersion` and the exit-code table already exist and are
  pinned (P5, closed), while three it does not spell out are open and blocking (P1 the plan in
  `--json`, P2 the inherited stdout, P3 the engine-surface predicate). Recorded here so the next reader
  does not re-derive them from the issue text.
- **L5** (sequencing, 2026-12-16) — T1 landed in #497 (`4d737dc`, shipped in `v2.1.0`). Next active unit
  is **T2** (`P2/S7`). Confirmed consecutive roadmap with `cutver-pr` (`odd/tasks/release-pr.md`, #505,
  ADR-0011): `cutver-mcp` T2-T9 runs first, and its T2 non-inheriting `--json` stdio guarantee also
  satisfies `cutver-pr` P2 directly.
