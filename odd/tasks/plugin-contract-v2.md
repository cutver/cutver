# Feature: Plugin Invocation Contract v2 (ABI envelope + real WASM fixture)

> **Status**: Shipped — the envelope and `PROTOCOL_VERSION = "1"`, the changelog-context enrichment
> (`crates/cutver-pdk/src/changelog.rs`, `crates/cutver-core/src/changelog/context/release.rs`) and RFC 0001
> are all in `main`. What is **not** here is the compatibility policy that tells an author what breaks and in
> which release it may break: #346 closed on 2026-12-05 handing that to `cutver/plugins`, where the plugins
> live (see *What shipped*)
> **Target Version**: v0.13.0 — the envelope landed in v0.12.0, the protocol field in v0.22.0-alpha.1
> **RFC**: [0001-wasm-plugin-architecture.md](../../docs/rfcs/0001-wasm-plugin-architecture.md)
> **Constitutional Law**: [CONTRACT.md](../../CONTRACT.md) (Pillars I, III, IV)
> **Blocks**: `cutver/plugins` — first official plugin (`github-releases`, capability `changelog.v1`)

---

## Problem

The WASM plugin path shipped in v0.11.0/v0.12.0 has never executed a real plugin, and two ABI defects
make the first official plugin unimplementable:

1. **Export naming.** The host resolves a plugin export by the raw capability string
   (`wasm.rs`: `plugin.call::<&[u8], Vec<u8>>(capability, payload)`), so it looks for an export named
   `changelog.v1`. The Extism Rust PDK `#[plugin_fn]` macro discards its attribute argument and emits
   `#[no_mangle] extern "C" fn <identifier>()`, so a dot is impossible. The documented ABI cannot be
   satisfied by the reference PDK.

2. **Missing operation discriminator.** `manifest.v1` multiplexes `ManifestReadRequest` and
   `ManifestWriteRequest`, and `lifecycle.v1` multiplexes `PreBumpPayload`, `PostBumpPayload` and
   `PostReleasePayload`, all over the same `invoke` call with no `operation` field. A plugin can only
   guess by sniffing JSON fields. `ProcessDriver` does not even receive the capability string, and the
   already-parsed `events = ["on_post_release"]` config is never transmitted.

3. **No coverage.** No `.wasm` artifact exists anywhere in the repository. The only WASM tests use
   `MINIMAL_WASM` (an 8-byte module header) to exercise SHA-256 verification and capability gating.

## Design

A single explicit envelope for every plugin invocation:

```rust
pub struct PluginInvocation {
    pub capability: String,          // "changelog.v1"
    pub operation: String,           // "render" | "read" | "write" | "on_pre_bump" | ...
    pub payload: serde_json::Value,  // unchanged capability DTO
}
```

- **WASM**: one stable export, `invoke`. The envelope is the Extism input; the response DTO is the
  Extism output.
- **Process**: the envelope is written to stdin, replacing the bare payload.
- Capability DTOs are unchanged on the wire inside `payload`.

---

## Acceptance Criteria
- [x] `PluginInvocation` envelope defined in `src/plugin/dto/invocation.rs`, exported from `src/plugin/dto.rs`, with serde round-trip tests.
- [x] `PluginDriver::invoke` takes the envelope; `WasmDriver` calls the single `invoke` export; `ProcessDriver` writes the envelope to stdin.
- [x] Every `PluginManager::dispatch_*` supplies an explicit `operation` for all four capabilities.
- [x] A real WASM fixture exists and an integration test proves the WASM path end-to-end (request in, rendered out).
- [x] `ChangelogRenderRequest` carries `repository`, `compare_url`, `is_prerelease` and `contributors` so changelog plugins can render new-contributor and compare-link sections.
- [x] RFC 0001 documents the invocation envelope, the single `invoke` export, and the operation names.
- [x] Zero clippy warnings with and without `--features plugins`, canonical formatting, green suite.

**Superseded in part, 2026-12-06.** The three lines above were unchecked and the `## What shipped`
paragraph below still said "the enrichment half is not", although the enrichment shipped in
`crates/cutver-pdk/src/changelog.rs:20-41` and RFC 0001 documents the envelope at `:74-92`. The
document now matches the tree. The one thing this feature did **not** produce — the compatibility policy
that tells an author what breaks and in which release — was decided on 2026-12-06 to live in
`docs/reference/plugin-compatibility.md` in this repository, not here.

---

## Task Breakdown

### Work unit 1 — ABI envelope (core)
- [x] Task 1: Add `PluginInvocation` in `src/plugin/dto/invocation.rs` + serde tests; re-export from `src/plugin/dto.rs`.
- [x] Task 2: Change `PluginDriver::invoke` to accept `&PluginInvocation`; update `WasmDriver` to a single `invoke` export and `ProcessDriver` to write the envelope to stdin.
- [x] Task 3: Add an `operation` argument to `dispatch_raw` and supply explicit operations in every `dispatch_*`.

### Work unit 2 — Real WASM fixture, end-to-end proof and false-coverage closure
- [x] Task 4: Add an inline WAT fixture compiled by the `wat` dev-dependency, exporting `invoke`, and prove the path end-to-end through `WasmDriver` and `PluginManager` in `tests/wasm_plugin.rs`.
- [x] Task 4b: Close the false-coverage gaps found by independent verification: rename the misnamed registration-only WASM test, make `MockEchoDriver` assert `(capability, operation)`, and add discriminating envelope guards to the three process-plugin integration scripts.

### Work unit 3 — Changelog context enrichment
- [x] Task 5a: Core computes first-time contributors. Add an honest `git::list_authors_before`, carry `first_time_contributors` through `AssembleContextParams` and `ReleaseContext`, and populate it at both release call sites with a fail-safe policy. — in `main`: `crates/cutver-core/src/git/log/authors.rs`, populated at `crates/cutver-core/src/bump/exec/changelog.rs`.
- [x] Task 5b: Extend `ChangelogRenderRequest` with `repository`, `compare_url`, `is_prerelease` and a `contributors` list carrying `is_first_contribution`, mapped from `ReleaseContext`, with serde defaults for compat. — in `main`: `crates/cutver-pdk/src/changelog.rs`, mapped at `crates/cutver-core/src/changelog/context/release.rs`.
- [x] Task 6: Document the invocation contract and operation names in RFC 0001. — in `main`: `docs/rfcs/0001-wasm-plugin-architecture.md`.

### Verification
- [x] Task 7: Full verification suite. — the suites this feature owns are green in `main`, and the scope the
  document is about is closed; the compatibility policy it never produced now lives at
  `docs/reference/plugin-compatibility.md`.

---

## Evidence & Verification
- **Branch**: `feat/plugin-contract-v2`
- **Commit**: work-unit commit on this branch, subject `feat(plugin)!: replace capability-as-export ABI with an explicit invocation envelope` (15 files, +520/-42)
- **Validation**:
  - `cargo fmt -- --check`: ok
  - `cargo clippy --all-targets --all-features -- -D warnings`: ok, 0 warnings
  - `cargo test`: ok (lib 332 passed; new WASM suite compiles to 0 tests without the feature)
  - `cargo test --features plugins`: ok (lib 337 passed; `tests/wasm_plugin.rs` 3 passed, 0 failed)
  - `git diff -- Cargo.lock`: one added line under the `cutver` package dependency list; **no new `[[package]]` block** (confirmed: 328 packages before and after)
  - Independent verification (3 rounds): all four gates reproduced each time; the pre-existing WASM path was found completely unexecuted by the suite, and two residual test defects found after the fixture landed were fixed and proven by reproducing the shell guards against correct, swapped and absent envelopes

---

## What shipped

The whole contract is in `main` and pinned. What this feature did not produce is the compatibility
policy — what breaks, and in which release it may break — which now lives at
`docs/reference/plugin-compatibility.md` in this repository.

| Half | Where, today | Since |
| :--- | :--- | :--- |
| `PluginInvocation` envelope: `protocol`, `capability`, `operation`, `payload` | `crates/cutver-pdk/src/invocation.rs:15-24`, re-exported at `crates/cutver-pdk/src/lib.rs:20` | v0.12.0 (`3710632`) |
| `PROTOCOL_VERSION = "1"`, written on every envelope and read back from an answer | `crates/cutver-pdk/src/invocation.rs:11` | v0.22.0-alpha.1 (`96e4189`, #371) |
| The wire contract both sides obey, including the refusal of an answer that declares another protocol | `tests/plugin_wire_contract.rs:124,150`, against `crates/cutver-pdk` `0.2.0` (`crates/cutver-pdk/Cargo.toml:3`) | `0.2.0` |

The paths the acceptance criteria below spell (`src/plugin/dto/invocation.rs`) are the pre-extraction ones: the
contract crate moved out of the engine, so the envelope now lives in `crates/cutver-pdk`.

## Notes
- Breaking change to the plugin ABI is acceptable: no third-party plugin is published.
- The process driver also gains the capability string, which it previously could not observe.

### The `wat` dev-dependency is not a new crate

`wat` is already in `Cargo.lock` as a real dependency of `wasmtime` and `wasm-compose` (both pulled in by
`extism`), so adding it as a dev-dependency introduces **zero** new crates to the resolved graph. Dev-dependencies
never ship in binaries, so `cargo build` without `--features plugins` remains dependency-free (Pillar VI.4).

### Decision: the core computes first-time contributors

The `github-releases` plugin renders a GitHub-style "New Contributors" section, but a WASM plugin runs
sandboxed with no filesystem or network access, so it cannot inspect git history. The host must decide who is
new.

The safe direction matters: falsely announcing a long-time contributor as a newcomer is worse than omitting the
section. So when `prev_tag` is absent the release is genuinely a first release and every contributor is new,
but when the prior history cannot be read the result is **empty**, never the whole contributor list.

A WAT guest **cannot** return data by exporting its own linear memory and pointing `output_set` at it. In Extism 1.30
the host reads call output from the Extism kernel's own memory (`extism:host/env`), and importing that memory as a
non-function export is explicitly rejected (`linked modules cannot access non-function exports of extism kernel`).
A static `(data ...)` segment in the guest's memory is invisible to the host and the call returns the correct
**length** of zeroed bytes — a silent, confusing failure.

The guest must allocate and write through the kernel: `alloc` -> `store_u8` (or `input_load_u8` to copy input) ->
`output_set`. The first version of the fixtures got this wrong and failed RED with all-zero output.

Rust `extism-pdk` plugin authors never see this: the PDK handles allocation and output internally.
