---
title: Serialization Compatibility
description: Wire formats and version counters for compiled assets, saves, and FFI payloads.
---

Recite uses explicit, versioned MessagePack contracts at each persistence and host boundary so
readers can reject incompatible formats instead of misinterpreting bytes:

| Boundary                         | Codec &amp; version                   | Version field(s)                                   |
| -------------------------------- | ------------------------------------- | -------------------------------------------------- |
| **Compiled assets (`.recitec`)** | Deterministic MessagePack (`0` / `0`) | `format_version`, `compiler_compatibility_version` |
| **Saved sessions (snapshots)**   | MessagePack (`1`)                     | `snapshot_format_version`                          |
| **FFI output batches**           | Named-map MessagePack (`0`)           | `batch_format_version`                             |
| **FFI condition payloads**       | MessagePack callback                  | Bound to C ABI version                             |

Compact JSON is used for human/CI inspection (`recite trace`, `recite schema inspect`, `recite save
inspect --format json`) rather than binary runtime exchange.

Hosts must reject unsupported versions. The Unity adapter and native loaders enforce this when
reading batches or assets. These fields are wire version counters. The format major in the
[support policy](/reference/support/#conditions-for-stability) describes the compatibility window
that starts when Recite declares a format stable. Until then, formats may change between minor
releases. Recompile `.recitec` assets when upgrading.
