---
title: JSON and CSV imports
description: Map explicit fields from flat records to validated Recite source.
---

The JSON reader accepts an array of flat objects, and the CSV reader accepts a header row followed
by records. Both require a JSON mapping file with exact, case-sensitive field names. This mapping
matches the checked examples:

```json
{ "block": "node", "text": "text", "id": "id", "speaker": "speaker", "target": "next" }
```

Only `block` and `text` mappings are required. Omit optional mappings when your input lacks those
fields. Every configured field must appear in each record and contain a string. Empty optional
values mean no ID, speaker or jump.

```sh
recite import fixtures/import/lines.json --from json --mapping fixtures/import/mapping.json
recite import fixtures/import/lines.csv --from csv --mapping fixtures/import/mapping.json
```

Each row or object emits a plain dialogue line, and consecutive records with the same block belong
together. A non-empty target ends that block with a static jump (`END` means termination), and a
block cannot be reopened later in the input. Speakers must be native identifiers. Native validation
catches duplicate IDs and missing targets; `--schema` also checks the game's declarations.

Unmapped fields are reported, including their JSON Pointer or CSV column/header. Repeated JSON keys,
repeated CSV headers, multiple mappings to one field, missing fields and non-string mapped values
are rejected. Embedded scripts, nested choice arrays, conditions, effects, metadata, multiline text,
markup and interpolation need manual migration. The CSV parser handles quoted commas, and the report
distinguishes record locations from physical text lines.

Use the [inspection and write workflow](/migration/importer-boundaries/) to review a partial result.
Neither reader infers semantics from familiar-looking names. Engine-native resources, spreadsheet
formatting and formulas, scenes and runtime save files do not fit this input shape. Export a bounded
table explicitly or migrate those parts manually.
