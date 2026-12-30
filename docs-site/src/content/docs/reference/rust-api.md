---
title: Rust API
description: Supported Recite crates, how they layer together, and how to browse their Rustdoc.
---

Rustdoc is the complete API reference for the workspace crates. Build and open it locally from a
checkout:

```bash
cargo doc --workspace --no-deps --open
```

Published crate documentation lives on docs.rs once each crate is published.

<figure class="doc-diagram">
  <figcaption>Crate layering</figcaption>
  <div class="doc-layers">
    <div class="doc-layer-row">
      <div class="doc-node doc-node-box">
        <strong>recite-adapter</strong><span>engine-neutral driver</span>
      </div>
      <div class="doc-node doc-node-box">
        <strong>recite-bevy</strong><span>Bevy 0.20 plugin</span>
      </div>
      <div class="doc-node doc-node-box">
        <strong>recite-ffi · recite-godot</strong><span>C ABI &amp; GDExtension</span>
      </div>
    </div>
    <div class="doc-layer-row">
      <div class="doc-node">
        <strong>recite-parser</strong><span>syntax &amp; source maps</span>
      </div>
      <div class="doc-node">
        <strong>recite-compiler</strong><span>validation &amp; .recitec</span>
      </div>
      <div class="doc-node doc-node-plate">
        <strong>recite-runtime</strong><span>sessions &amp; resume</span>
      </div>
      <div class="doc-node">
        <strong>config · build · import</strong><span>manifests &amp; migration</span>
      </div>
    </div>
    <div class="doc-layer-row">
      <div class="doc-node doc-node-stamp">
        <strong>recite-core</strong>
        <span>identifiers · values · diagnostics · schema model · compiled format</span>
      </div>
    </div>
  </div>
</figure>

## Supported crates

Recite is pre-release (`0.x`), so Rust APIs may still change between minor versions. The crates
below are the intended public library surface for 1.0:

| Crate                                                 | Purpose                                                    |
| ----------------------------------------------------- | ---------------------------------------------------------- |
| [`recite-core`](https://docs.rs/recite-core/)         | Identifiers, values, diagnostics, and schema model         |
| [`recite-parser`](https://docs.rs/recite-parser/)     | Source parsing and source mapping                          |
| [`recite-compiler`](https://docs.rs/recite-compiler/) | Validation, compilation, and POT extraction                |
| [`recite-runtime`](https://docs.rs/recite-runtime/)   | Deterministic dialogue sessions and save resume            |
| [`recite-build`](https://docs.rs/recite-build/)       | Saved-project build preparation and publication            |
| [`recite-config`](https://docs.rs/recite-config/)     | Project configuration and capability contracts             |
| [`recite-adapter`](https://docs.rs/recite-adapter/)   | Engine-independent host driver                             |
| [`recite-bevy`](https://docs.rs/recite-bevy/)         | Bevy 0.20 companion plugin ([Bevy guide](/adapters/bevy/)) |

Public error, event, request, and output enums in these crates are `#[non_exhaustive]`, so match
them with a wildcard arm. An enum stays exhaustive only where its Rustdoc explains why—for example
`DialogueEvent`, where every host must handle every variant. The structs for `recite.project.toml`,
user configuration, schema declarations, and compile and start requests are `#[non_exhaustive]` too.
Build one by loading it, from its constructor, or from its `Default`, then set the fields you need.

## Program and internal crates

These crates exist to deliver Recite's tools and bindings; their contract is the program or protocol
they implement rather than a stable Rust API:

- `recite` and `recite-lsp`: the [CLI](/reference/cli/) and language server.
- `recite-ffi`: the C ABI (versioned independently).
- `recite-godot`: the [Godot GDExtension](/adapters/godot/).
- `recite-bevy-macros` implements the derives that games import from `recite-bevy`.
  `recite-protocol` implements the CLI's structured output. Both ship with their consumers at the
  exact release version.
- `recite-ui`, `recite-import`, `recite-fixture`, `recite-prose`, `recite-benchmarks`, and
  `recite-fixturegen`: internal support crates for Recite's interface text, migration, runtime
  fixtures, prose checking and `recite bench`. They're published so the tools install from
  crates.io, and the tools depend on them at the exact release version.
- `recite-playground`, `recite-testkit`, `recite-perf`, and `recite-release`: workspace-only, not
  published.
