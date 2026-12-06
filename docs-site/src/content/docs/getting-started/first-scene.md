---
title: First Scene
description: Create a project, play its scene, edit it, and run it headlessly from a fixture.
---

This walkthrough starts a project, plays its scene, changes it, and runs it without anyone at the
keyboard. It needs only the CLI; no engine or adapter is involved. Every command below is the real
invocation, and the output is what it prints.

## Create a project

```bash
recite new my-story
cd my-story
```

```text
ok  created a project in my-story
next: cd my-story && recite play
```

`recite new` writes four files, and never overwrites one that already exists:

- `recite.project.toml`, the project manifest. It names one scene, `start`, the compiled asset it
  builds into, and the block it begins at.
- `src/main.recite`, the scene's script.
- `tests/start.toml`, a fixture that answers the scene's choice so it can run headlessly.
- `.gitignore`, which keeps the `build/` folder out of version control.

Commands that work on a project find it from the folder you run them in, or any folder above.

## Play it

```bash
recite play
```

`play` builds the project in memory and starts its scene. Pick a choice by its number or ID and
press Enter. `?` shows the keys, and Ctrl-C quits. `recite play --ui plain` reads choices from
standard input instead, which suits screen readers and scripts.

## Read the script

`src/main.recite` holds two blocks:

```recite
:: start default speaker=narrator

> @welcome
  This is your first scene. Change these words, save, and play it again.

? @choice_look
  Look around.
  -> look_around

? @choice_finish
  That's enough for now.
  -> END

:: look_around speaker=narrator

> @look_around_line
  Every line and choice ends with an ID. Keep it when you change the words, and translations and saves will still find it.

-> END
```

- `::` starts a block. `default` marks the block a compiled asset starts from when nothing names
  another, and `speaker=narrator` gives every line in the block a speaker unless a line says
  otherwise. The manifest lists the speakers that take part in the scene.
- `>` is a line, with its text indented beneath it.
- `?` is a choice the player can take, and `->` says where it goes: another block, or `END`.
- `@welcome` and the other `@` names are stable IDs. Localisation, saves and tests key on them, so
  keep an ID when you edit its text.

## Change it

Add a line to the `look_around` block, above its `-> END`, without an ID:

```recite
>
  The lamp is still warm.
```

`recite validate` checks the project's sources without running anything:

```text
error[RECITE_ID001]: line header must include a stable line id
   --> src/main.recite:19:1
   |
19 | >
   | ^
   = help: end the line header with `@id`, or run `recite id assign`
```

You can write a readable ID yourself, or let Recite pick one:

```bash
recite id assign src/main.recite
```

```text
ok  assigned 1 stable ID in src/main.recite
```

The new line's header now ends with a generated ID such as `@d7fy42j`. Yours will differ: IDs are
generated fresh, which makes a clash with an ID added on another branch unlikely.

The language server offers the same fix in your editor. While you write, `recite watch .` rebuilds
the project's asset each time you save and reports problems as they appear.

## Run it headlessly

A game, or a test, runs the compiled asset. Build it into the path the manifest names:

```bash
recite compile -o build/main.recitec
```

The fixture in `tests/start.toml` answers the scene's one prompt. The key names the block the prompt
is in, and the value is the ID of the choice to take:

```toml
[choices]
start = "choice_look"
```

```bash
recite run build/main.recitec --fixture tests/start.toml
```

```text
NARRATOR   This is your first scene. Change these words, save, and play it again.  welcome
choose
     >  1  Look around.  choice_look
        2  That's enough for now.  choice_finish
NARRATOR   Every line and choice ends with an ID. Keep it when you change the words, and translations and saves will still find it.  look_around_line
           The lamp is still warm.  d7fy42j
end        end of the conversation
```

A speaker's name appears when the speaker changes. The same fixture gives the same run every time.
If a fixture has no answer for a prompt, `run` names the key it needs. `recite trace` prints the run
as structured JSON for snapshot tests and CI, and `recite coverage` reports which lines and choices
the project's fixtures reach:

```bash
recite coverage build/main.recitec
```

```text
build/main.recitec from 1 fixture, starting at start
  tests/start.toml: completed in 5 steps
blocks: 2 of 2 entered
lines: 3 of 3 delivered
choices: 1 of 2 selected, 1 more offered
branch arms: 0 of 0 taken; arms are named by source location and move when the source above them changes

not reached by these fixtures:
  choice @choice_finish at src/main.recite:10:1, offered but not selected
```

## Extract text for translation

```bash
recite extract
```

This prints gettext POT entries whose `msgctxt` is each line's stable ID. Prose edits keep that ID,
but gettext matches the source text too, so refresh catalogues and review translations after
changing prose.

From here, the [complete example](/examples/headless-cli/) adds a schema, conditions, effects your
game performs, and localised runs. The [source format reference](/reference/source-format/) covers
every statement, and the [CLI reference](/reference/cli/) covers every command.
