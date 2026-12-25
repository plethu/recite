---
title: Exporting to Yarn Spinner
description: Turn a Recite project into a Yarn Spinner project, with its line IDs and translations.
---

`recite export --format yarn` turns a Recite project into a Yarn Spinner 3 project. Your Recite
files aren't changed.

```sh
recite export --format yarn
```

This shows what would change, then the command that writes the project. `--output` writes it to a
new folder:

```sh
recite export --format yarn --output harbour-yarn
```

If something can't carry over as it was, Recite asks before writing. Add `--accept-partial` to skip
the question.

## What you get

| Path               | What it holds                                                  |
| ------------------ | -------------------------------------------------------------- |
| `NAME.yarnproject` | The project file to open in Yarn Spinner.                      |
| `*.yarn`           | One file for each `.recite` file.                              |
| `Variables.yarn`   | A variable for each placeholder, if your dialogue has any.     |
| `NAME.ysls.json`   | The functions and commands your game needs to provide, if any. |
| `locales/*.csv`    | A string table for each language, if you have translations.    |

If you imported the project from Yarn Spinner, nodes and lines get their original names and IDs
back.

## How it maps

| Recite                       | Yarn Spinner                                                         |
| ---------------------------- | -------------------------------------------------------------------- |
| Block                        | Node                                                                 |
| Line and choice IDs          | `#line:` tags                                                        |
| Speaker                      | `Name:` before the line, using the schema's display name             |
| Metadata                     | Hashtags on lines and options, headers on nodes                      |
| Condition                    | Function                                                             |
| Effect                       | Command                                                              |
| `:if`, `:match`, `requires=` | `<<if>>`                                                             |
| Placeholder                  | Variable, which your game sets                                       |
| Plural line                  | `[plural]` markup                                                    |
| Translation                  | String table row. Lines without a translation keep their source text |

## What changes

The preview points at each of these in your files.

`RECITE_EXPORT001` means something is written differently:

- Some names change, because Yarn Spinner doesn't allow `.` or `-` in names and keeps some for
  itself.
- A line break inside a line becomes a space.
- Deferred effects run when they're reached, instead of at the end of the dialogue.
- Tags and backslashes inside a plural line are dropped, and `%` becomes the count.
- Some languages use the same plural text for counts that had their own.
- Yes-or-no placeholders show as `True` or `False`.
- In the text a condition gives its function, `"` becomes `'` and `\` is doubled.
- Whole numbers above 16,777,216 are rounded.

`RECITE_EXPORT002` means something is left out:

- the reason a choice is unavailable
- `echo` on a choice, because Yarn Spinner sets this in the game
- metadata with spaces or symbols that a hashtag can't hold

Saves and recordings aren't exported.

Yarn Spinner also reads tags in the values your game gives a placeholder. If players can type a
name, put a backslash before any `[` or `]` in it.
