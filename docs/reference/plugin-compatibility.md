# Plugin compatibility

What a plugin author may rely on across cutver releases, and what cutver may change without breaking them.
This is the promise behind `PROTOCOL_VERSION = "1"` (`crates/cutver-pdk/src/invocation.rs:11`); the wire
shape itself is in [Plugin authoring](../guides/plugin-authoring.md), and the rules every surface obeys are
in [the machine contract](../internals/machine-contract.md).

## The ABI is one envelope

Every invocation, on either runtime, is the same four-field envelope
(`crates/cutver-pdk/src/invocation.rs:15-24`):

| Field | What it carries |
| :--- | :--- |
| `protocol` | The envelope generation the host speaks. Always written, never defaulted. |
| `capability` | What the host is asking for, such as `changelog.v1`. |
| `operation` | Which operation inside that capability, such as `render`. |
| `payload` | The request DTO for that capability and operation, as JSON. |

The answer is whatever the operation returns, optionally declaring `protocol` back.

## What stays compatible, and for how long

Within `protocol: "1"`, cutver follows `CONTRACT.md` Pillar VII: a surface is never removed in the
release that announces its replacement.

- **The envelope only grows.** No field is removed, renamed or re-typed inside version 1. New keys may
  appear, and both sides ignore the ones they do not know: nothing in the ABI sets
  `serde_json`'s `deny_unknown_fields`, and the host reads the answer with
  `serde_json::from_value` (`crates/cutver-core/src/plugin/dto.rs:58`). A plugin that decodes into a
  struct of its own must not set that attribute either, or the next additive key becomes its break.
- **Capabilities and operations only grow.** A new `capability` or `operation` value can arrive in any
  release. A plugin is only ever asked for one it declared it handles, so an older plugin is not sent a
  capability it never heard of. Using a capability your target cutver does not carry is not a
  compatibility question: it is a decode error at install or load time.
- **`protocol` is the only breaking switch.** A host that reads a declaration it cannot handle refuses
  with `ProtocolMismatch`, naming the host's version and the plugin's
  (`crates/cutver-core/src/plugin/dto.rs:43-56`). The comparison is textual, so the value is stringified
  first: `"protocol": 1` is accepted as `"1"`, while `2`, `null`, `true` and `["1"]` are refused. Write it
  as a string; the integer happens to match, which is a coincidence of the comparison and not a second
  spelling this contract blesses.

## What a version bump costs, and the promise around it

Bumping `PROTOCOL_VERSION` breaks every installed plugin that declares the previous value: the host
refuses it rather than running it. That is why the rule is not inventable — a bump is a **major** release
of cutver, and it is announced in a release **before** the one that stops accepting the old value, the
same two-release rule Pillar VII states for renames.

**Stated as the gap it is:** today the host accepts exactly one value, so the announcing release has no
tolerant reader behind it yet. Keeping the promise above needs a release that accepts the previous value
while it announces the next one, and no such code exists. Until it does, treat a `PROTOCOL_VERSION` bump as
an immediate break and plan it as a major.

## What this page does not promise

- **Payload compatibility inside a capability.** Each capability's request DTO follows the rule above, but
  a field an operation reads is not separately versioned; the enforcement is the capability test suite.
- **Runtime behaviour.** A lean build has no WebAssembly runtime, so a WASM plugin fails with
  `WasmNotSupported` and a `runtime = "process"` plugin loads. That is a build flag, not an ABI version
  ([the plugin reference](plugins.md) has the failure text).
- **Anything about the registry.** Digests, versions and publication are described in
  [the plugin reference](plugins.md); this page covers only what crosses the process boundary.

## Where the rule is enforced

`tests/plugin_wire_contract.rs` pins the envelope fields and the refusal of a foreign `protocol` value: the
refusal is the host's, read from the answer an author writes, and the tests cover `2`, `null`, `true` and
`["1"]`. `crates/cutver-pdk` is published as its own crate with its own version
(`crates/cutver-pdk/Cargo.toml`), so a plugin can depend on the contract without depending on the binary.
For bump rules across the CLI, crates, actions, plugins, and skills, see the [Ecosystem Versioning Policy](versioning-policy.md).
