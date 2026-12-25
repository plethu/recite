---
title: JSON and CSV imports
description: Map flat JSON object arrays or CSV tables to validated Recite source.
---

For a file from `recite export --format json`, see
[Exporting to JSON](/migration/exporting-json/#importing-it-again).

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
dispatch,route_parcel,dispatcher,"Express parcel for Elm Street, needs a signature before noon.",
dispatch,route_shortcut,dispatcher,"Cut through the park lane, the high street is dug up again.",confirm
confirm,route_sent,dispatcher,"Logged you out. Ring the bell if the lobby door is locked.",END
```

```sh
recite import lines.csv --mapping mapping.json
recite import lines.json --mapping mapping.json
```

Pass `--schema schema.json` to check speakers and declarations, and `--output <DIR>` to write the
project. Without a mapping file, run `recite import` with no files in the folder that holds the
records: it guesses which column holds what from their names and lets you confirm or correct it.

## Rejected vs. manual constructs

- **Rejected outright:** repeated JSON keys or CSV headers, two mapping keys pointing at one column,
  missing configured fields, or non-string values. Unmapped columns are reported with their JSON
  Pointer or CSV column and header.
- **Migrate manually:** nested choice arrays, embedded scripts, conditions, effects, metadata,
  multiline prose, markup, interpolation, spreadsheet formulas, and engine-native resources.

Follow [importing a project](/migration/importer-boundaries/) to review what carries over before
writing the project.
