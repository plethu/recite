---
title: Inspecting an import
description: Inspect source mappings and losses before writing editable Recite source.
---

`recite import` reads one document and prints a JSON inspection report to stdout. It writes files
only when you pass `--output <DIR>` targeting a directory that does not exist yet—creating
`report.json` and `imported.recite` without ever overwriting existing source. (A failed write can
leave a new, incomplete directory; inspect it before retrying elsewhere.)

```sh
recite import input.twee --from twee
recite import input.twee --from twee --schema schema.json --output migrated
```

The input family is always explicit: `json`, `csv`, `twee`, `ink`, or `yarn`. Once you adopt the
generated `.recite` file, edit it directly and preserve its IDs—`import` is a one-way conversion,
not an incremental sync.

<figure class="doc-diagram">
  <figcaption>Import outcomes</figcaption>
  <div class="doc-split">
    <div class="doc-node doc-node-stamp">
      <strong>recite import</strong>
      <span>convert + validate · JSON report on stdout</span>
    </div>
    <svg class="doc-fork" viewBox="0 0 32 120" preserveAspectRatio="none" aria-hidden="true">
      <path d="M 0 60 L 14 60 L 14 18 L 30 18" class="f-teal" />
      <path d="M 0 60 L 30 60" class="f-plum" />
      <path d="M 0 60 L 14 60 L 14 102 L 30 102" class="f-muted" />
    </svg>
    <div class="doc-outcomes">
      <div class="doc-node doc-node-plate">
        <strong>complete · exit 0</strong>
        <span class="d-accent">writes with --output · all constructs converted and valid</span>
      </div>
      <div class="doc-node doc-node-box">
        <strong>partial · exit 0 (inspect)</strong>
        <span class="d-plum">requires --accept-partial to write · skipped, lossy, or unresolved items</span>
      </div>
      <div class="doc-node">
        <strong>invalid · exit 1</strong>
        <span>writing always refused · bad input/mapping or validation error</span>
      </div>
    </div>
  </div>
</figure>

## Report items and diagnostic codes

Each mapping in `report.json` links a generated line in `imported.recite` back to its original ID
and source location (text span, JSON Pointer, or CSV logical record row/column/header—quoted
multiline CSV records keep logical record numbers rather than physical line numbers).

| Code                 | Kind       | Meaning                                                                                                                               |
| -------------------- | ---------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `RECITE_IMPORT001`   | Rejected   | Bad input syntax or invalid mapping file.                                                                                             |
| `RECITE_IMPORT002`   | Skipped    | Unsupported construct; text readers hold back the entire affected block rather than lifting dialogue out of conditions.               |
| `RECITE_IMPORT003`   | Lossy      | Value normalised during conversion (e.g. leading/trailing whitespace trimmed on dialogue or choice text); marks the import `partial`. |
| `RECITE_VALIDATE051` | Unresolved | Speaker not declared in `--schema`; kept as written with closest typo suggestion and marks the import `partial`.                      |

Native parser and validator diagnostics keep their usual codes and point into `imported.recite`.
Missing targets caused by a held-back block fail native validation, though candidate source remains
in the JSON report for review.

## Stable IDs across imports

- Valid Recite IDs are preserved after lowercasing—including Yarn `#line:` tags (a leading `_` is
  prepended when a tag starts with a digit).
- Duplicate source IDs are kept so native validation surfaces the collision directly.
- Records without an ID receive a deterministic generated ID derived from the input path and record
  location. Pass `--source-id` so generated IDs stay identical even if the checkout path changes.

## Multi-file imports

When converting a project split across multiple files:

1. Pick one file to keep the `default` entry block and pass `--no-default` on every other file.
2. Give each file a stable `--source-id` so identically named passages in different files generate
   distinct block IDs.
3. Declare cross-file jumps with `--target-source <TargetName>=<source-id>::<dest-recite-path>`:

```sh
# 1. Import the file defining `End` without a default block
recite import story/south/input.twee --from twee \
  --source-id story/south/input.twee \
  --no-default \
  --output out/south

# 2. Import the file jumping to `End` and map it to its final path
recite import story/north/input.twee --from twee \
  --source-id story/north/input.twee \
  --target-source End=story/south/input.twee::dialogue/south.recite \
  --output out/north
```

Place `out/north/imported.recite` and `out/south/imported.recite` at `dialogue/north.recite` and
`dialogue/south.recite`, then run `recite validate` across the assembled project so declared
cross-file targets and the single `default` block are verified together.

Sample inputs live under
[`fixtures/import`](https://github.com/plethu/recite/tree/main/fixtures/import).
