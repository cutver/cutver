# ADR-0022: Hybrid gix read-only Git adapter behind GitPort

**Status**: proposed
**Date**: 2026-12-31
**Owner**: repository maintainer
**Review date**: 2027-06-30
**Issue**: #563

**Implementation**: tracked in #563 (not started).

## Context

Every Git operation in `cutver-core` currently spawns a `git` subprocess directly under
`crates/cutver-core/src/git/`:

- `command.rs` shells out to `Command::new("git")` with no port or adapter seam.
- `status.rs`, `tags.rs`, `ops.rs`, `remote.rs`, and `log/` (`range.rs`, `package.rs`, `authors.rs`)
  all couple domain callers (`plan`, `bump`, `doctor`, `changelog`, `guard`, `hooks`) to CLI stdout
  and stderr parsing.
- In workspaces, `commits_by_package_with_range` (`crates/cutver-core/src/git/log/package.rs`)
  runs one `git log --full-history -- :(top,literal)...` subprocess per declared package plus one
  range query (N+1 processes).
- Under the updated Platform Contract (`CONTRACT.md` Pillars I.4, VI.4, and VII.1), `cutver-core`
  and `cutver` CLI may offer opt-in Cargo features on demand (including native Git, network, and
  cryptographic adapters) while keeping `default = []` lean and offline, preserving operational
  safety, memory safety (pure-Rust defaults), and performance.

As of December 2026, **`gix` 0.91.1** (Rust edition 2024, MSRV 1.95 <= Cutver MSRV 1.99.0) provides
mature pure-Rust plumbing for repository discovery, refs, tags, `describe`, `rev-walk`, `mailmap`,
tree diffing, and index/worktree status. At the same time, its own `crate-status.md` marks write,
signing, hook, push, and Git 3.0 storage surfaces incomplete.

## Viability matrix (gix 0.91.1)

| Surface | Status in `gix` 0.91.1 | Verdict | Evidence |
| :--- | :--- | :--- | :--- |
| Local refs, tags, `rev_parse`, `current_branch`, `remote_url`, `latest_tag` | Supported (`gix-ref`, `gix-revision`) | **Viable (`git-gix`)** | `crate-status.md` lines 88, 135, 146, 861-868, 1066-1092 |
| Commit history, author extraction, mailmap, first-time contributors | Supported (`gix-revwalk`, `gix-mailmap`) | **Viable (`git-gix`)** | `crate-status.md` lines 90-92, 209, 622-624, 871 |
| Per-package commit selection (`commits_by_package_with_range`) | Single revwalk + tree-to-each-parent diff (`gix-diff`, `gix-pathspec`) | **Viable (`git-gix`)** | `crate-status.md` lines 115, 291-304, 635-638 |
| Working-tree status (`require_clean_tree_except`, `status_files`) | Partial (`tree with index`, `fsmonitor`, `sparse`/`split-index` open) | **Viable with parity gate** | `crate-status.md` lines 128, 826-834; must pass `tests/clean_tree_exemptions.rs` |
| Network `ls-remote` (`remote_tag_exists`) | HTTP via pure-Rust TLS (`reqwest`/`rustls`); `ssh://` still spawns `ssh`; remote helpers `[ ]` | **Opt-in Phase 2 (`git-gix-net`)** | `crate-status.md` lines 527-528, 555-561, 605; CLI fallback for SSH/helpers |
| Mutations: `stage`, `commit`, `tag`, `update_floating_tag`, `push` | Incomplete (`push`, signing, hooks, index-to-tree, V4/split-index) | **Not viable in 0.91.1** | `crate-status.md` lines 53, 140, 162, 172-186, 599-602, 706-714, 926-937 |
| Git 3.0 formats (`reftable`, `SHA-256` refs) | Incomplete | **Fallback to CLI** | `crate-status.md` lines 56, 178, 1061, 1094-1106 |

## Decision

Seven rules.

1. **Split `GitPort` into `GitReader` and `GitWriter` with `HybridGitAdapter`.**
   Introduce `GitReader`, `GitWriter`, and `HybridGitAdapter<R, W>` inside
   `crates/cutver-core/src/git/`. `GitCliAdapter` wraps the existing subprocess implementation as
   the default backend with zero behavior change. Callers depend on the port traits rather than
   direct `Command::new("git")` invocations.

2. **Gate local `gix` reads behind `git-gix` with minimal pure-Rust features.**
   Keep `git-gix` disabled by default in `crates/cutver-core/Cargo.toml` until parity and size
   measurements are approved. Configure `gix` with `default-features = false` and only local
   read-only features:

   ```toml
   gix = { version = "0.91", optional = true, default-features = false, features = [
     "revision", "mailmap", "status", "sha1", "index",
     "attributes", "excludes", "dirwalk", "blob-diff",
   ] }
   ```

   Exclude `blocking-network-client`, `worktree-mutation`, `credentials`, and
   `encoding-western`/`encoding-legacy`/`encoding-asian` (saves ~1.4 MB of compressed transcoding
   tables noted in `gix/Cargo.toml`) so `git-gix` stays strictly offline and lean.

3. **Add optional `git-gix-net` for self-contained `ls-remote` in Phase 2.**
   Under `CONTRACT.md` Pillar VII.1, downstream consumers and CLI builds may opt into a separate
   `git-gix-net` feature enabling `gix`'s pure-Rust HTTP transport (`blocking-network-client` with
   `rustls`, zero OpenSSL or `curl` C bindings) for `remote_tag_exists`. Because `ssh://` still
   invokes external `ssh` and remote helpers remain unimplemented in `gix 0.91.1`, SSH and
   custom-helper URLs fall back transparently to `GitCliAdapter`.

4. **Implement viable local reads in `GixReadAdapter`.**
   Move refs, tags, `latest_tag` (floating major tag skip), `rev_parse`, `current_branch`,
   `require_branch`, `remote_url`, `has_remote`, log traversal, author/mailmap resolution, and
   `commits_by_package_with_range` onto `GixReadAdapter`. Replace the N+1 `commits_by_package`
   subprocess loop with a single revwalk plus tree-to-each-parent diffs preserving `--full-history`
   merge semantics and `AnchoredPathspec` literal matching. Enable `gix`-backed status only after
   passing `tests/clean_tree_exemptions.rs` byte-for-byte.

5. **Fail over automatically on unsupported repository extensions.**
   When opening a repository reports `extensions.refStorage = reftable`,
   `extensions.objectFormat = sha256`, or unsupported index extensions, `GixReadAdapter` delegates
   that repository cleanly to `GitCliAdapter`.

6. **Keep all mutations on `GitCliAdapter` until upstream `gix` reaches safety parity.**
   `stage`, `commit`, `commit_ext`, `tag`, `update_floating_tag`, `push`, `push_tag`, and
   `push_tag_force` stay on `GitCliAdapter` strictly for operational safety and completeness: SSH/GPG
   signing (`commit.gpgSign`, `tag.gpgSign`, #559), client-side hooks (`core.hooksPath`),
   receive-pack refusal stderr capture (#490), and host credential/SSH helpers.

7. **Graduation path and differential equivalence gate.**
   Run `GitCliAdapter` and `GixReadAdapter` side-by-side on identical fixture repos (worktrees,
   packed refs, `.mailmap`, floating tags, nested packages, empty commits, dirty/untracked
   exemptions) and report binary size delta and latency benchmarks (Pillar VI.4). As upstream
   `gix` completes `push`, signing, hooks, `reftable`, or index-to-tree in future versions, each
   capability graduates behind `GitPort` via opt-in Cargo features without breaking callers.

## Alternatives

| Option | Trade-off | Verdict |
| :--- | :--- | :--- |
| Keep CLI-only indefinitely | Zero new crates, simplest code | **rejected**: retains N+1 `git log` overhead and leaves no port seam for embedders or acceleration |
| Full `gix` replacement in 0.91.1 | Single pure-Rust backend | **rejected**: `push`, signing, hooks, index-to-tree, and `reftable` are incomplete today |
| `git2` / `libgit2` C bindings | Mature write APIs | **rejected**: introduces unsafe C/OpenSSL/libssh2 toolchains violating Pillar I.4 pure-Rust preference |
| **This record**: hybrid `GitPort` + opt-in `git-gix` (+ Phase 2 `git-gix-net`) | Two read paths + differential test suite | **proposed** |

## Consequences

- **Easier**: hot read paths (`plan`, `bump`, `doctor`, `changelog`, workspace package filtering)
  avoid spawning repeated `git` subprocesses.
- **Easier**: embedders and CLI users opt into `git-gix` and `git-gix-net` on demand while
  `default = []` stays lean, fast, and offline.
- **Easier**: mutations, signing, hooks, push diagnostics, and Git 3.0 formats keep exact upstream
  `git` behavior and operational safety.
- **Harder**: requires maintaining a differential equivalence suite and measuring size/latency per
  feature combination (Pillar VI.4).

## Traceability

- Tracking issue: #563 (slices S1-S6).
- Contract boundaries: `CONTRACT.md` Pillars I.1, I.4, IV.3, VI.4, and VII.1.
- Existing Git boundary: `crates/cutver-core/src/git.rs`, `command.rs`, `status.rs`, `tags.rs`,
  `ops.rs`, `remote.rs`, `log/range.rs`, `log/package.rs`, `log/authors.rs`.
- Verification gates: `tests/lean_dependency_graph.rs`, `tests/clean_tree_exemptions.rs`,
  `crates/cutver-core/api-signatures.txt`.
- Related PRs/issues: #490 (receive-pack stderr capture), #559 (SSH-signed release commits/tags).
- Upstream references: `GitoxideLabs/gitoxide` `crate-status.md` and `gix/Cargo.toml` (`0.91.1`),
  `GitoxideLabs/gitoxide#12` (signed commits and tags).
