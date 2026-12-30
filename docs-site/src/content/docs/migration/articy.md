---
title: Importing from articy:draft X
description: Preview a manifest and package JSON export and turn supported dialogue into a Recite project.
---

Use the complete-project manifest/package JSON layout. Check that `manifest.json` has
`Settings.ExportVersion` set to `"2.1"`, `set_UseScriptSupport` set to `"True"`, and an empty
`set_TextFormatter`. Keep each included package's `Files.Objects` and any referenced `Files.Texts`
and `ObjectDefinitions.Types` JSON files beside the manifest. Recite expects `Objects` and
`ObjectDefinitions` arrays in their respective files, and localisation entries keyed by text key and
culture name, with a `Text` field for each culture. The separate Technical JSON layout and other
export layouts are outside this importer’s scope.

```sh
recite import --from articy articy_json/manifest.json
recite import --from articy articy_json/manifest.json --output migrated
```

Use `--accept-partial` after reviewing any reported losses. The preview includes the source file and
JSON location of each finding in structured output. In a package with a texts file, each spoken line
must resolve to a key in that file. A missing base-language key or a loop that never reaches a line
stops the import.

Recite starts at the sole Dialogue or FlowFragment with a connected entry pin and no incoming link.
It follows single-pin paths through dialogue fragments, hubs and jumps within their flow scope.
Dialogue fragments supply lines, entities supply speaker IDs from technical names, and the first
non-voice language supplies the source text. Additional text languages become PO catalogues. Pass
`--locale fr --catalog fr=locales/fr.po` when playing the generated project to preview French, if
that catalogue is present. The original-names sidecar records changed block and line IDs.

Scripted nodes, pin scripts, populated template features, ambiguous fan-out, choices, multiple entry
or exit pins, and container exits need manual migration. Imported paths stop at those transitions.
Review pin and node conditions as schema queries, and instructions and output pin scripts as schema
effects. Speaker display labels, rich text, assets, hierarchy metadata and game state are outside
the supported layout.
