---
title: Serialization Compatibility
description: Recite's current wire-format decision and future migration gate.
---

Recite keeps its current MessagePack contracts. The full checked-in decision lives in the
[serialization compatibility decision](https://github.com/plethu/recite/blob/main/docs/serialization-compatibility.md);
this page records that contract in the published reference.

The boundaries are separate:

- compiled assets use deterministic MessagePack with `format_version = 0` and
  `compiler_compatibility_version = 0`;
- runtime snapshots use the current MessagePack codec with snapshot format `1`;
- FFI output batches use named-map MessagePack with `batch_format_version = 0`;
- FFI condition payloads use the current MessagePack callback contract and have no independent
  version.

Compact JSON is inspection-only. A future encoding needs a named artefact, measured evidence from
Recite, an explicit versioned boundary, typed-model migration, and conformance for every shipped
host. New FFI encodings must follow the
[C ABI compatibility contract](https://github.com/plethu/recite/blob/main/docs/c-abi-boundary-design.md#output-payload-encoding).
Hosts must reject unsupported batch versions; Unity already enforces this in its batch decoder.
