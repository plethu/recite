---
title: Exporting to JSON
description: Export a whole Recite project as one JSON file for your own engine or tools.
---

```sh
recite export --to json --output harbour-json
```

The project's scenes, dialogue, comments, finished translations and schema are written to
`harbour.json`, with the same IDs as in Recite.

This block:

```recite
:: quay default speaker=hale
> @morning
  Morning. Take this lantern.
? requires=(wanted()) @row_out
  Row out.
  -> END
```

becomes:

```json
{
  "id": "quay",
  "default": true,
  "speaker": "hale",
  "statements": [
    {
      "type": "line",
      "id": "morning",
      "speaker": "hale",
      "text": "Morning. Take this lantern."
    },
    {
      "type": "choice",
      "id": "row_out",
      "text": "Row out.",
      "requires": { "call": { "function": "wanted" } },
      "target": null
    }
  ]
}
```

## Reading it

Every property is documented in
[`recite-dialogue-v1.schema.json`](https://github.com/plethu/recite/blob/main/schemas/recite-dialogue-v1.schema.json).
You can generate types from it.

- Check `format_version` first. A new version means your code needs updating.
- Start at a scene's `block`, or at the block with `default`.
- The conversation ends at a `null` target, or at the end of a block.
- Offer choices in a row together. In Recite, a choice whose `requires` condition is false is still
  shown, marked as unavailable.
- Text is in Recite's syntax: `{name}` is a placeholder and `[name]` is markup. `\[`, `\]`, `\{` and
  `\}` are plain brackets and braces.

## Importing it again

```sh
recite import harbour.json --output harbour
```

This makes a new project. Unfinished translations, recordings and the other settings in
`recite.project.toml` aren't in the JSON, so copy those yourself.

An imported project can carry its original spellings in an optional `original_names` object.

```json
{
  "from": "yarn",
  "blocks": { "Mill": "Ｍill" },
  "ids": { "morning": "Morning", "_7go": "7Go" }
}
```

`from` names the source family. Each map goes from a Recite ID defined in the document to its
original spelling. Omitted entries keep the Recite spelling. Projects without a mapping omit
`original_names` entirely. Spellings must be nonempty, with no surrounding whitespace or control
characters. Recite rejects unknown keys and collisions, including a spelling that would duplicate an
unmapped name in the same map. Yarn block spellings must be node identifiers. Yarn line and choice
spellings can contain letters, numbers, underscores, hyphens, dots and colons.

Scenes, jumps and translation keys in JSON continue to use Recite IDs. Import saves the mapping in
`original-names.toml`, for export back to the same authoring tool. Provenance covers names only.
