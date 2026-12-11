# Lock/manifest agreement gate

S2 of `odd/tasks/ecosystem-gates.md`, task T2: a gate that fails when `Cargo.lock` disagrees with
the manifests, **before** any CI leg runs a `--locked` command. One work unit, route inline.

## Specs

- **S1** — Verbatim, `odd/tasks/ecosystem-gates.md`: "**S2** — A gate fails when `Cargo.lock`
  disagrees with the manifests, before any CI leg runs a `--locked` command."
- **S2** — Verbatim, same file: "**T2** — S2. Route: writer. Where: `tests/` or a
  `scripts/check.sh` step; must fail on a lock older than the manifests without touching the
  network."
- **S3** — Verbatim, same file, the incident the gate is written for: "`chore(engine): move
  cutver-core to 0.4.0` moved both manifests and not `Cargo.lock`. Every CI leg died at its first
  `--locked` command with `cannot update the lock file … because --locked was passed`, costing a
  full push-to-red cycle. `cargo tree --locked --no-default-features` reproduces it in seconds."
- **S4** — Verbatim, same file, the ordering the cycle chose: "T2 first. It is the cheapest, it
  needs no design, and it would have saved a full CI cycle on this session's own change."
- **S5** — Verbatim, S5 of the same document, which binds this gate like every other: "**S5** —
  Each gate is proven by making it fail: a mutation that the gate catches is the gate's own test.
  A gate that has never been red is a claim, not a check."

## Tasks

- **T1** — `scripts/lock-agreement.sh`: the comparison, POSIX `sh` plus one `awk` pass, no cargo,
  no network. S1, S2, S3.
- **T2** — `tests/lock_agreement_gate.rs`: red on a member version that moved without the lock, red
  on a member absent from the lock, green control on an agreeing fixture. S5.
- **T3** — Wiring: `scripts/check.sh` gains a `lock` step as the **first** step, and
  `.github/workflows/ci.yml` gains a step before its first `--locked` command. Pinned by T2's last
  two tests. S1.
- **T4** — `docs/internals/local-gate.md`: the new step in the table, and why it cannot be a cargo
  command. S1.
- **T5** — One commit on a feature branch: **`21f8f05`**, on `feat/lock-manifest-agreement-gate`, created
  off `main` (`82a52e8`). The branch is **not pushed** and no pull request exists: push and pull
  request are the owner's decisions, not this task's. This line lands as its own documentation commit,
  because recording a SHA inside the commit it names would change that SHA.

## Log

- **L1** (verbatim, the authorizing request) — "dale, y de paso el 490", followed by the owner's
  selection from the offered options: "T2 — gate de Cargo.lock".
- **L2** — Context read before writing: `odd/tasks/ecosystem-gates.md` (spec and evidence),
  `scripts/check.sh` (steps and their order), `Cargo.toml` (workspace members, dev-dependencies),
  `tests/lean_dependency_graph.rs` (the precedent for a shape gate plus its wiring test),
  `docs/internals/local-gate.md`, `.github/workflows/ci.yml:50-100` (step order) and
  `tests/ci_workflow_contract.rs` (what is pinned: job names and leg wiring, not steps).
- **L3** (decision) — The gate is a shell script rather than a `#[test]`: an outdated `Cargo.lock`
  makes cargo fail while resolving, so a `cargo test` gate cannot run before the failure it is
  meant to explain. The test file therefore proves the script instead of replacing it.
- **L4** (decision) — Scope of the comparison is the workspace members' `name`/`version` against
  their source-less `Cargo.lock` entry, which is exactly the reported incident. Deliberately not
  covered, so it is not mistaken for coverage: a requirement tightened within what the lock already
  satisfies, path dependencies outside the workspace, and checksums.
- **L5** (evidence, first run of the proof suite) — `cargo test --test lock_agreement_gate` went red
  5/6, and the red was a real defect in the gate, not in the test: handed a Windows path
  (`D:\development\workspaces\cutver`), `awk -v lock_path=…` expanded the backslashes as escape
  sequences, so `FILENAME == lock_path` never matched and `Cargo.lock` was parsed as one more
  manifest — the gate reported every package as missing from the lock. The manual run had passed
  because Git Bash's `pwd` yields a POSIX path. Fixed by normalizing `ROOT` through `cd`/`pwd` and by
  identifying the lock file through `ARGV[ARGC-1]` instead of `-v`. This is the failure mode S2 was
  written against: a check that passes on the author's path shape and lies on another.
- **L6** (evidence) — The ordering pins failed on their own comment text: the first `--locked`
  occurrence in both files was inside the comment that quotes the incident. Both now read the first
  **non-comment** line, matching the precedent in `tests/lean_dependency_graph.rs`, so the assertion
  cannot be satisfied by prose.
- **L7** (independent verification, `gentle-ai-verify`, `Risk: item 5`) — Verdict **FAIL** on the first
  delivery, with the behaviour itself sound. Every probe it ran independently passed: repo green,
  Windows-style paths green, `dash` green, drifted fixtures red naming both versions, no network, no
  writes, `cargo test --test lock_agreement_gate` 6/6. The failures were coverage claims:
  - **B1, a silent green**: a trailing comment after a table header (`[workspace] # crates live here`)
    is legal TOML and made the header compare unequal, so the member list came back empty and the gate
    passed on a drifted lock. Fixed by stripping the comment before comparing, in both passes.
  - **A4/A6, coverage stated too broadly**: a leftover lock entry for a package no member declares was
    green, and the gate lived only in the `test` job while `test-plugins` and `publish-dry-run` run
    `--locked` too and GitHub runs jobs concurrently. A4 is now declared in the script header as a
    known blind spot (telling it apart from a path dependency outside the workspace needs the resolved
    graph); A6 is fixed by giving every job that runs `--locked` its own step, pinned per job.
  - **A1/A2/A5, fail-closed noise**: an unquoted manifest list broke on a path containing a space, and
    an unquoted member list expanded a glob against the caller's directory, naming a package from a
    different repository. Fixed with `set --` (each manifest its own argument) and `set -f` (no
    globbing), and a glob member now fails closed naming the missing manifest.
  - **A3**: `version.workspace = true` produced a red with an empty version in the message. Now read
    against `[workspace.package] version`.
  - **A7**: `unexercised()` returned, so six checks reported `ok` without running. It now fails loudly.
  All five fixes landed with a regression test each, except A1/A5 (message-only) and A4 (declared).
- **L8** (evidence) — After the correction batch: `cargo test --test lock_agreement_gate` 9/9,
  `cargo fmt --all --check` clean, `cargo test --test ci_workflow_contract` green (the job wiring it
  pins is untouched: steps were added inside existing jobs), and `sh scripts/check.sh` PASS with the
  lock step green as step 1.
