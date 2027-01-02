# Serialization compatibility decision

This note defines Recite's binary boundaries and the safeguards for replacing a published format.
The [support policy](https://recite.plethu.co.uk/reference/support/#conditions-for-stability)
defines when Recite can declare each surface stable and what it will support after that declaration.

## Decision

Version each binary surface independently:

| Surface                | Current contract                                                                     | Boundary                                                                                                                                                                                                                                     |
| ---------------------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Compiled assets        | Validated flat envelope v1                                                           | The runtime reads borrowed tables. Canonical logical identity retains the v0 MessagePack projection.                                                                                                                                         |
| Runtime snapshots      | MessagePack encoding of `DialogueSessionSnapshot` with `snapshot_format_version = 1` | Hosts store snapshot bytes as opaque save data. Exact restore validates the payload fingerprint and identity; resume relocates a save in a patched asset through its stable-ID anchor.                                                       |
| Preview snapshots      | MessagePack preview envelope with `version = 1`                                      | The envelope preserves preview state and embeds the validated session snapshot.                                                                                                                                                              |
| FFI output batches     | Named-map MessagePack with `batch_format_version = 0`                                | The [C ABI boundary](c-abi-boundary-design.md#output-payload-encoding) owns buffer, status, ordering, and host-copy rules; the batch is not the compiled-asset wire.                                                                         |
| FFI condition payloads | MessagePack argument arrays and tagged result maps; no independent format version    | The ABI owns this payload and its buffer lifetimes. Host result and error storage remains valid after callback return until the next condition callback for that session or the enclosing Recite operation returns, whichever happens first. |

These are five compatibility surfaces, even where they currently use the same codec. They are not
one shared version: compiled assets expose their format and compiler-compatibility versions,
snapshots expose their snapshot format and carry asset identity, and batches expose their batch
format. Condition payloads have no independent version and are fixed by the current ABI contract. A
compiler, crate, or host version does not silently select a different reader. Compact JSON remains
an inspection encoding for fixtures, debugging, and CLI tooling. It is not a second runtime asset,
snapshot, or FFI format.

Readers reject unsupported encoding and compatibility versions, including FFI batch versions, before
interpreting payloads. They never guess support from incidental fields or silently fall back. The
[C ABI contract](c-abi-boundary-design.md#output-payload-encoding) currently has no negotiation; a
future FFI format needs an explicit ABI-major change, additive versioned entrypoint or versioned
envelope design.

### The initial v1 snapshot contract

Runtime snapshots carry canonical compiled payload identity, checked before exact restore. Header
and source fingerprints alone cannot detect changed effect arguments or semantic tables. Snapshots
also carry a revision-independent resume anchor, block digests and complete deferred and pending
effect requests, so a save can resume in a patched asset without reading the asset it was saved
against. Saves are the one durable artifact that outlives a content patch; that is why their
position is anchored to authored IDs rather than to table indices or positional effect IDs.

Both session snapshots and preview envelopes use their initial v1 format. Development snapshots may
be discarded and regenerated. Readers reject malformed snapshots, including those missing required
payload identity. A reader must never invent missing identity from the asset supplied during
restore.

## Legacy compiled assets

The offline `recite upgrade` command converts MessagePack assets to flat bytes without recompiling
source. The importer is private to the CLI. The preserved canonical payload identity lets existing
saves restore exactly. Game loaders accept flat assets. Runtime snapshots and FFI payloads use their
existing MessagePack contracts.

## Unpublished format corrections

Before the first tagged release, intentional compiled v0 corrections are permitted. Update models,
codecs, validation, inspection and fixtures together, with byte changes reviewed. Snapshot v1
corrections follow the same rule; discarded development snapshots need no migration reader. FFI
batches and condition payloads keep their own contracts. After the first release, compiled changes
follow explicit format/compatibility version rules.

## Future format gate

The migration requirements below apply when replacing a published format.

Consider a replacement for one named artifact only when a measured Recite requirement or shipped
host needs it. Migration must go through typed Recite models. An accepted candidate must provide:

- an explicit encoding identifier, format and compatibility versions, and an unambiguous boundary
  probe;
- a deterministic profile defining typed mappings, limits, malformed-input rules and inspection;
- preservation of the artifact's IDs, source maps, ordered metadata, fingerprints, reason trees,
  effect IDs, locale, trace counters and traversal state;
- encoded-size, release encode/decode, allocation and relevant load/memory measurements on named
  fixtures;
- typed-model equality, round-trip, malformed-input, determinism and old/new reader tests; and
- conformance through every shipped host claiming the artifact, including ABI buffer lengths,
  allocator ownership, statuses, callback non-reentrancy and condition errors where applicable.

The first rollout is additive or dual-read. Writers keep producing the old format until the
migration is proven.

## Migration and deprecation

The preservation and evidence requirements above apply to each conversion.

Retirement must satisfy the support policy for the affected surface. Before any old reader is
removed, each published artifact and host must be rebuilt, converted, explicitly retired, or covered
by a supported reader. Document the deprecation and removal decision for each artifact.

- Compiled assets are rebuildable. Retire the old reader only after supported toolchains and hosts,
  plus published assets, are accounted for and the breaking release is documented.
- Durable runtime saves require an old-reader or conversion path, backup and release guidance,
  asset-identity and snapshot validation, and a breaking compatibility decision before the old path
  is retired. Hosts must not rewrite opaque snapshot bytes merely to inspect them.
- FFI v0 remains through its ABI-major contract. An additive versioned surface does not authorise
  its removal; an explicit ABI deprecation/removal decision and the artifact accounting above still
  apply.

## Evidence required to revisit this decision

An authorised comparison must exercise the gate above using the deterministic fixture generator and
one hand-reviewed fixture covering every compiled tag, repeated metadata, source maps, lookups,
fingerprints, all effect modes, a pending blocking effect and nested FFI reason trees. Include real
Rust, C# and Godot/Unity host decoding. FlatBuffers and Cap'n Proto must also measure how mapped or
direct reads affect load time and heap use; Protobuf must measure generated-schema maintenance
costs.
