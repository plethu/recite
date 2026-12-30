---
title: Exporting a project
description: Export a Recite project to Ink, Twine, Yarn Spinner or JSON.
---

You can export a Recite project to [Ink](/migration/exporting-ink/),
[Twine](/migration/exporting-twee/) or [Yarn Spinner](/migration/exporting-yarn-spinner/). Ink and
Yarn Spinner carry line and choice IDs. Yarn Spinner uses string tables, while Ink and Twee write a
separate story per language. Use [JSON](/migration/exporting-json/) to carry scenes, schema,
dialogue and finished translations together.

[Mapped CSV and flat JSON records](/migration/json-csv-engine-native/) are import-only. Their
columns can carry lines and static jumps, and Recite's project JSON carries the full dialogue.

You can also [import an articy:draft X project](/migration/articy/). Recite cannot recreate its
packages or templates.

Run `recite export` in a terminal to choose a target. For a project, review the preview and choose a
new folder. Pass `--to` to preview a specific target without writing anything.

```sh
recite export --to ink
```

The preview lists source locations for changes and omissions, counts what each source file
contributes, and prints a command that writes to a new folder.

```sh
recite export --to ink --output harbour-ink
```

If the conversion is partial, Recite asks for confirmation in a terminal. In automation, review the
preview and pass `--accept-partial` with `--output` to proceed. Use `--format structured` to read
the report as newline-delimited JSON.

Add `--game` to get game code too. See [Ink](/migration/exporting-ink/#in-your-game) or
[Yarn Spinner](/migration/exporting-yarn-spinner/#in-your-game).

Saves and recordings aren't exported.
