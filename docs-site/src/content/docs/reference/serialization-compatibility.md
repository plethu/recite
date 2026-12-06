---
title: Serialization Compatibility
description: Wire formats and version counters for compiled assets, saves, and FFI payloads.
---

Recite uses explicit, versioned MessagePack contracts at each persistence and host boundary so
readers can reject incompatible formats instead of misinterpreting bytes:

| Boundary                         | Codec &amp; version                   | Version field(s)                                   |
| -------------------------------- | ------------------------------------- | -------------------------------------------------- |
| **Compiled assets (`.recitec`)** | Deterministic MessagePack (`0` / `0`) | `format_version`, `compiler_compatibility_version` |
| **Saved sessions (snapshots)**   | MessagePack (`1`)                     | Snapshot format version                            |
| **FFI output batches**           | Named-map MessagePack (`0`)           | `batch_format_version`                             |
| **FFI condition payloads**       | MessagePack callback                  | Bound to C ABI version                             |

Compact JSON is used for human/CI inspection (`recite trace`, `recite schema inspect`, `recite save
inspect --format json`) rather than binary runtime exchange.

Hosts must reject any unsupported `batch_format_version` or asset version rather than falling back
silently—the Unity adapter and native loaders enforce this directly. Before 1.0, these format
versions may still bump between minor releases; recompile `.recitec` assets when upgrading.
