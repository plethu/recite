# Release binary size

The `recite` and `recite-lsp` binaries are what most people download. This note records their
measured sizes, what changed them, and when to revisit the decisions.

## Measurements

Measured on 11 December 2026 for `x86_64-unknown-linux-gnu` with the `dist` profile (thin LTO), as
release candidates build them.

| Build                                    | `recite`   | `recite-lsp` |
| ---------------------------------------- | ---------- | ------------ |
| `dist`, symbols kept                     | 40,369,152 | 30,921,944   |
| `dist` with `strip = "symbols"`          | 30,652,008 | 23,784,792   |
| `dist`, stripped, without `recite bench` | 27,521,400 | —            |

On 12 December, after `recite bench` moved behind the `bench` feature, the release `recite` measured
27,597,648 bytes and `recite-lsp` 23,923,256.

Stripping saves 24% of `recite` and 23% of `recite-lsp`. `recite bench` and the benchmark harness it
links, including the language server's benchmark hooks, add 3,130,608 bytes (10%) to the stripped
`recite`. The roadmap's 37 MB and 29 MB estimates were close to the unstripped sizes.

## Decisions

| Question                   | Decision                                         | Reason and reopening condition                                                                                                                                                                                                                                                                                                                                                                                                               |
| -------------------------- | ------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Strip release symbols      | Adopt `strip = "symbols"` in `dist`              | A quarter of each binary, and nothing reads them: Recite collects no crash reports. Revisit if it ever does, which would call for split debug info rather than embedded symbols.                                                                                                                                                                                                                                                             |
| Where `recite bench` ships | Behind the `bench` Cargo feature, off by default | `recite bench` makes up 10% of the stripped CLI, and few people who download Recite use it to measure their own projects. Release builds do not include it; `cargo install recite --features bench` adds it, and a build without `bench` says so when `recite bench` runs. On 12 December, the maintainer chose the smaller download over keeping one way to install Recite. Revisit with #523 (one binary for the CLI and language server). |
| Watching for growth        | Ceilings per target in the release build         | `scripts/release/binary-size-ceilings.txt` holds the measured size plus 10% for each measured target; release candidates report every target's sizes and fail a measured one that grows past its ceiling. Other targets get ceilings once one of their builds is measured.                                                                                                                                                                   |
