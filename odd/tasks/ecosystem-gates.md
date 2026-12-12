# Ecosystem gates

Proposal for the cycle after `1.0.x` stabilization. **Not authorized work**: the owner picks the order and
the scope; this document exists so the next session starts from evidence instead of re-deriving it.

Why these four and not the backlog: the stabilization cycle fixed three defects, and **four of the five red
builds that cycle produced were not caused by the diff that triggered them**. Each came from a boundary
between two pieces that nothing checks — the plugin against the host, the engine against the registry, a
fixture against a config table the host had removed. Fixing the defects did not remove the boundaries.

## Specs

- **S1** — A gate fails when `cutver-core`'s public signatures differ from the engine's last published tag
  and its version did not move.
- **S2** — A gate fails when `Cargo.lock` disagrees with the manifests, before any CI leg runs a `--locked`
  command.
- **S3** — The plugin repository's end-to-end job runs when the **host** changes, not only when the plugin
  does.
- **S4** — The debt this cycle declared is paid: `bump::doctor` returns a named `Diagnosis { drifts,
  version }` instead of `(Vec<Drift>, Version)`, and a live `format = "plugin"` process dispatch is covered
  on a non-unix host.
- **S6** — The closing phase refuses to start unless the floating major tag can move: the force push is
  probed before the bump writes anything, the way `[needs.publish]` already refuses a missing token.
- **S7** — The closing phase (release tag, floating tag, `[publish] commands`, release object, assets,
  promotion) completes as one unit or not at all. A failure inside it leaves a state that can be finished,
  not one that must be published in pieces.
- **S5** — Each gate is proven by making it fail: a mutation that the gate catches is the gate's own test.
  A gate that has never been red is a claim, not a check.

## Tasks

- **T1** — S1. Route: writer. Where: a test under `crates/cutver-core/tests/` that compares a committed
  signature snapshot against the package version, plus the snapshot itself. **Landed**: see
  `odd/tasks/engine-api-snapshot.md` for the design it settled on (a `syn`-derived snapshot, no nightly
  toolchain, no reachability resolver) and its proofs.
- **T2** — S2. Route: writer. Where: `tests/` or a `scripts/check.sh` step; must fail on a lock older than
  the manifests without touching the network.
- **T3** — S3. Route: needs a decision in `cutver/plugins` (a `schedule`, or a `workflow_dispatch` that
  `cutver` calls on release). No code in this repository.
- **T4** — S4. Route: writer, two commits; the first changes a published signature, so it pays S1's cost.
- **T5** — S5. Route: inline, per gate, as each lands.
- **T6** — S6. Route: writer. Where: the closing phase's preflight, beside the `[needs.publish]` check.
- **T7** — S7. Route: writer, after the cause of the `v1` rejection is known.

## Evidence, per finding

- **S1**: this cycle published `cutver-core` **0.4.0 and 0.5.0 within one hour**, because each unit changed
  a signature the CLI consumes and `Publish dry-run` compiles the packaged CLI against the engine on the
  registry (`crates/cutver-core/src/bump/exec/guard.rs` at the time of 0.4.0). The detecting signal did not
  exist until the last gate of the pipeline. A signature snapshot would have named it in the commit.
- **S2**: `chore(engine): move cutver-core to 0.4.0` moved both manifests and not `Cargo.lock`. Every CI leg
  died at its first `--locked` command with `cannot update the lock file … because --locked was passed`,
  costing a full push-to-red cycle. `cargo tree --locked --no-default-features` reproduces it in seconds.
- **S3**: `cutver/plugins`' end-to-end job clones `cutver`'s default branch on purpose — testing against the
  host's current state is the point — but the workflow only triggers on changes to that repository. `cutver`
  1.0.0 removed the `[project]` table, the fixture still wrote it, and the job stayed red with nobody
  looking, because no plugin commit happened after the removal. Fixed in `cutver/plugins#5`.
- **S4**: `bump::doctor`'s pair is crude for a published crate; the process-plugin dispatch path is
  `#![cfg(unix)]`-only, so a Windows developer cannot exercise it locally (`tests/changelog_plugin.rs`).

## Order

T2 first. It is the cheapest, it needs no design, and it would have saved a full CI cycle on this session's
own change. T1 next, because it is the one that costs permanent crates.io versions when missing. T3 is third
because it lives in another repository and needs the owner's decision there. T4 last: it is debt, and paying
it before S1 means paying S1's cost again to prove the debt was worth it.

## State handed over

Verified at the moment of writing, and to be re-verified rather than trusted:

- `main` carries the stabilization cycle: `#472` (release date), `#474` (one plugin read per document),
  `#475` (plugin-entry lookup pin), `#478` (hermetic needs test), `#480` (revert of the manual bump).
- `cutver-core` **0.5.0** is on crates.io; the crate's version must move again before a signature change ships.
- **`v1.0.1` is half cut, on purpose, and that state is the fifth finding.** Measured, by query: `main` is
  `30dbd4c` and the tag `v1.0.1` exists, while crates.io is still at 1.0.0 and no release object exists.
  What happened: `git push origin +refs/tags/v1:refs/tags/v1` was rejected by the remote with
  `! [remote rejected] v1 -> v1 (failed)` and no policy message, so the phase stopped before
  `[publish] commands`. This was the first release in which `v1` had to **move** — it was created at 1.0.0 as
  an annotated tag — so that path had never run. The floating tag was then moved by API to the `v1.0.1` tag
  object, and a job re-run still cannot finish: `cutver publish` now refuses because the release tag it would
  create already exists, and `--resume --commit` runs `[publish] commands` only behind a `publish-1` success
  attestation, which the docs reserve for repeating a step rather than authorizing a first one.
- **The owner's rule governs the recovery**, verbatim: "nada se puede publicar si todo no está correcto … todo
  tiene que salir junto". So the crate must not be published alone to "finish" this, and an earlier idea in
  this document — make the floating tag non-fatal so the rest proceeds — is **withdrawn**: aborting there was
  correct. The defect is that the release could start without knowing the floating tag was immovable, and that
  it cannot be completed as a unit afterwards.
- The release **recipe** is a dispatch, never a local `cutver bump`: the workflow owns the bump, and `main`'s
  ruleset requires `CI gate` and `Exactly one type label`, so a local push is declined. Recorded in Engram
  as `cutver/release/recipe`.
- Local-only loose ends, harmless but confusing on resume: local `main` still carries the reverted bump
  commit, and the local `v1.0.1` tag was deleted. Re-fetch before branching.

## Log

- **L1** (verbatim, the cycle's directive) — "a partir de aquí debemos centrarnos en pulirmo y optimizar
  procesos en todo lo que comprende cutver para hacerlo lo más estable y confiable posible."
- **L2** — The four findings above were recorded as they happened, each with its measurement, so this
  document is not a reconstruction.
- **L4** (owner, decision, superseded by L5) — Fix the pipeline first, then finish `v1.0.1`.
- **L5** (owner, decision, in force) — **Revert to 1.0.0 rather than leave the release half cut.** Done in
  `#482`: `main` is back at 1.0.0 with no 1.0.1 changelog entry, the remote tag `v1.0.1` is deleted, and `v1`
  is back on its 1.0.0 tag object. Verified after the fact, by query: `main` `bfe401a`, `v1` = `5573cd6`,
  `v1.0.1` absent, crates.io 1.0.0, latest release `v1.0.0`. **Nothing is burned** — a tag can be deleted and
  recreated, unlike a crate version — so the next dispatch cuts 1.0.1 from zero. The order is: land S6 and S7
  first, then dispatch; without them the same release can stop at the same ref for the same unknown reason.
- **L3** — Declared out of scope here: `#360` (`init` does not cover the shipped surface), `#267` (one
  authority for version normalization), `#163` (plugin JSON Schema), `#29` (Helm), and `cutver-mcp` (`#324`).
  `#324` is sequenced after S1 on purpose: an MCP is an adapter over the CLI contract, and this cycle showed
  what happens when a consumer is built on an API that moves without a gate.
