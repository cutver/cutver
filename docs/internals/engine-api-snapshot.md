# The Engine API Snapshot

`cutver-core` is published on its own schedule: the binary's version says nothing about the crate's
API, so `[package] version` in `crates/cutver-core/Cargo.toml` moves by hand. A version that moves by
hand needs something that notices when a hand forgets, and this is it.

`crates/cutver-core/api-signatures.txt` records every public declaration of the crate, and
`crates/cutver-core/tests/api_signatures.rs` re-derives the surface from `src/` on every `cargo test`
and compares the two.

## Why it exists

One cycle published `cutver-core` **0.4.0 and 0.5.0 within an hour**, because each unit changed a
signature the CLI consumes and the only detector in the pipeline was `Publish dry-run` — the last gate
of the release. A pinned surface names the change in the commit that makes it, on all three platforms,
with no network and no extra toolchain.

## Changing the engine's surface

1. Decide the bump the change deserves: a breaking change needs a major or minor move, an addition a
   minor one.
2. Write it to `[package] version` in `crates/cutver-core/Cargo.toml`.
3. Refresh the snapshot, and commit both in the same commit:

   ```bash
   API_SNAPSHOT=update cargo test -p cutver-core --test api_signatures
   ```

The order is not a convention to remember; it is enforced. The refresh is refused while the version
still equals the version the snapshot records, so running it first changes nothing and writes nothing.
A version that moved without a refresh is a red too, because a snapshot that trails the manifest
cannot catch the next change.

## What is pinned, and what is not

Pinned, keyed by the module path that declares it: `pub` functions (signature only), structs, enums,
unions, type aliases, consts and statics (declaration only), traits (their items' signatures), `pub`
inherent-impl members, `pub mod` declarations, and `pub use` re-exports — one line per exported path,
so a reformat is not a change while a rename or a removal is.

Not pinned: bodies of functions and trait methods, const and static values, attributes of any kind
(doc comments, lints, derives, `#[error("…")]` messages), `pub(crate)`/`pub(super)`/private items, and
anything carrying `#[cfg(test)]`.

## What it deliberately does not do

**Reachability is not computed.** Resolving `crate::`, `self::`, `super::` and glob re-export paths is
name resolution, and a second, hand-written resolver inside a gate about trust would be the defect it
guards against. So a `pub` item inside a private module is pinned too. That is the shape that made
0.4.0 and 0.5.0 possible — `bump::exec::doctor` is a `pub` item in a private module, re-exported by
`pub use` — and a `pub mod` walk would have missed it. The cost is honest and small: changing such an
item moves the version, or, better, demotes it to `pub(crate)`.

**It does not decide which bump.** A breaking change that moves 0.5.0 to 0.5.1 passes the gate. That
judgement stays a human's, and the snapshot diff is what they judge.

**It does not pin trait impls.** A trait impl's contract is the trait's own definition, which is
pinned where the trait is declared.

**It cannot see what a macro generates.** `syn` reads declarations, so an item a `macro_rules!`
expands into is invisible to this test. `cutver-core` declares no `macro_rules!` at all (verified), and
a `#[macro_export]` macro is pinned by name — but a future macro that emits `pub` items would need
this gate taught about it, not left to trust.

## Working on the gate itself

The gate is a test, so a change to the gate changes the derived surface. Delete
`crates/cutver-core/api-signatures.txt` before refreshing after a change to the test, and read the
diff of the regenerated file: a generator bug shows up there as lines that vanished.

`crates/cutver-core/tests/api_signatures/proofs.rs` keeps the gate honest. Every failure the spec
names is a throwaway crate that test mutates on purpose, and one control test asserts the unchanged
case still passes — a gate that failed on everything would pass the rest.
