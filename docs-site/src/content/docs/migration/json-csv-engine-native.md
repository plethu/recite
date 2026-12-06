---
title: JSON and CSV imports
description: Map flat JSON object arrays or CSV tables to validated Recite source.
---

The JSON importer reads an array of flat objects; the CSV importer reads a headered table (quoted
commas and multiline records are supported). Both require an explicit, case-sensitive JSON mapping
file:

```json title="mapping.json"
{ "block": "node", "text": "text", "id": "id", "speaker": "speaker", "target": "next" }
```

| Mapping key | Required | Meaning                                                                    |
| ----------- | -------- | -------------------------------------------------------------------------- |
| `block`     | Yes      | Groups consecutive rows into a block (a block cannot be reopened later).   |
| `text`      | Yes      | Dialogue line text (non-empty string).                                     |
| `id`        | No       | Stable `@id` (empty string means generate one).                            |
| `speaker`   | No       | Structured `speaker=` identifier (must be a valid bare identifier).        |
| `target`    | No       | Static jump ending the block (`END` ends traversal; empty means continue). |

Omit any optional key your data does not have. Every configured key must exist on every row and hold
a string value.

## Example input and command

```csv title="lines.csv"
node,id,speaker,text,next
start,l_quiet,operator,"The station is quiet.",
start,l_move,operator,"Check the relay.",end
end,l_done,operator,"Signal restored.",END
```

```sh
recite import lines.csv --from csv --mapping mapping.json
recite import lines.json --from json --mapping mapping.json
```

Pass `--schema schema.json` to validate speakers and declarations during inspection.

## Rejected vs. manual constructs

- **Rejected outright:** repeated JSON keys or CSV headers, two mapping keys pointing at one column,
  missing configured fields, or non-string values. Unmapped columns are reported in the JSON report
  with their JSON Pointer or CSV column/header.
- **Migrate manually:** nested choice arrays, embedded scripts, conditions, effects, metadata,
  multiline prose, markup, interpolation, spreadsheet formulas, and engine-native resources.

Follow [inspecting an import](/migration/importer-boundaries/) to review reports before writing
`.recite` output.
