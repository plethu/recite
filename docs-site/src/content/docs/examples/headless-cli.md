---
title: Complete CLI workflow
description: Copy the five-scene sample project and validate, compile, localise, run, and trace it.
---

The sample project in `fixtures/realistic/v1-pack` contains five scenes, a typed schema, stable IDs,
conditions, all three effect modes, an `en-US` PO catalogue, and a deterministic runtime fixture.

## 1. Copy the sample project

With `recite` installed ([install guide](/getting-started/install/)), copy the fixture from a Recite
checkout into a temporary folder so you can edit freely:

```sh
work=$(mktemp -d)
cp -R fixtures/realistic/v1-pack "$work/dialogue"
cd "$work/dialogue"
mkdir -p build
```

## 2. Check and compile

Validate source syntax, stable IDs, metadata, and markup, then compile and verify the project
manifest:

```sh
recite validate src
recite id check src
recite validate src --only metadata --schema schema/realistic.schema.json
recite validate src --only markup --schema schema/realistic.schema.json
recite compile src --schema schema/realistic.schema.json -o build/dialogue.recitec
recite project validate --fresh .
```

`recite.project.toml` declares the schema, compiled output path, entry block, and participants.
`project validate --fresh` checks that `build/dialogue.recitec` exists and matches the current
source and schema, so run `compile` first.

## 3. Extract translations, run, and trace

```sh
recite extract src --schema schema/realistic.schema.json -o dialogue.pot
recite run build/dialogue.recitec --block arrival --fixture runtime-fixture.toml
recite trace build/dialogue.recitec --block arrival --fixture runtime-fixture.toml
```

- `extract` writes a gettext POT template keyed by each line and choice's stable ID (`ffee6p8`,
  etc.).
- `run` prints the dialogue transcript using the `en-US` PO catalogue and inputs declared in
  `runtime-fixture.toml`.
- `trace` outputs structured JSON records (lines, choices, conditions, and emitted effect requests)
  that stay byte-for-byte deterministic across runs—useful for snapshot assertions in CI.

## 4. Watch edits and integrate into an engine

Run `recite watch .` while editing `src/*.recite` to rebuild automatically on save while keeping the
last working `.recitec` intact whenever a save introduces a diagnostic.

From here:

- Wire the same commands into your project's CI with [testing dialogue](/guides/testing-dialogue/).
- Walk through broken-edit recovery and engine hot reload in
  [edit and refresh dialogue](/adapters/authoring/).
- Load `build/dialogue.recitec` in [Bevy](/adapters/bevy/), [Godot](/adapters/godot/), or
  [Unity](/adapters/unity/).
