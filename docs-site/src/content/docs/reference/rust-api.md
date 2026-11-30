---
title: Rust API
description: Which Recite crates are supported Rust API, and where their Rustdoc lives.
---

Rustdoc is the API reference for Recite crates. Build the current workspace reference with:

```bash
cargo doc --workspace --no-deps --open
```

Until crates are published, local Rustdoc is the reliable reference. Published references will live
on docs.rs.

## Supported crates

Recite is pre-release, so every Rust API may still change between minor versions. The crates below
are the ones intended as supported API at v1. `just release api` holds the crates in this
table to an additive-only budget against an accepted baseline.

| Crate                                                 | Purpose                                         |
| ----------------------------------------------------- | ----------------------------------------------- |
| [`recite-core`](https://docs.rs/recite-core/)         | Identifiers, values, diagnostics, schema model  |
| [`recite-parser`](https://docs.rs/recite-parser/)     | Source parsing and source mapping               |
| [`recite-compiler`](https://docs.rs/recite-compiler/) | Validation, compilation and POT extraction      |
| [`recite-runtime`](https://docs.rs/recite-runtime/)   | Deterministic dialogue sessions                 |
| [`recite-build`](https://docs.rs/recite-build/)       | Saved-project build preparation and publication |
| [`recite-config`](https://docs.rs/recite-config/)     | Project configuration and capability contracts  |
| [`recite-import`](https://docs.rs/recite-import/)     | Migration from other dialogue formats           |
| [`recite-adapter`](https://docs.rs/recite-adapter/)   | Engine-independent host driver                  |
| [`recite-ui`](https://docs.rs/recite-ui/)             | Fluent resources for Recite-owned interfaces    |

[`recite-bevy`](https://docs.rs/recite-bevy/) is a supported engine companion. Its compatibility is
checked by its own conformance and host tests rather than by `just release api`.

Public error, event, request and output enums in these crates, Bevy's included, are
`#[non_exhaustive]`, so new variants are additive; match them with a wildcard arm. An enum stays
exhaustive only where its Rustdoc says why, as `DialogueEvent` does: a host must handle every kind,
so adding one is a breaking change.

## Other crates

These crates are published or built for Recite's own programs. Their contract is the program or
protocol they implement, not their Rust items, which carry no stability promise.

- `recite-cli` and `recite-lsp`: the [command line](/reference/cli/) and the language server
  protocol. Their library targets exist for tests and packagers.
- `recite-ffi`: the C ABI, which has its own version line.
- `recite-godot`: the [Godot classes and signals](/adapters/godot/).
- `recite-prose`, `recite-benchmarks` and `recite-fixturegen`: implementation crates, published only
  because the CLI and language server use them for prose checking and `recite bench`.

`recite-playground`, `recite-testkit`, `recite-perf` and `recite-release` are not published.
