---
title: First Scene
description: Create a project, play its scene, edit it, and run it headlessly from a fixture.
---

This walkthrough starts a project, plays its scene, edits it, and runs it headlessly from a fixture.
It needs only the CLI—no game engine or adapter.

## Create a project

```bash
recite new my-story
cd my-story
```

```text
ok  created a project in my-story
next: cd my-story && recite play
```

`recite new` writes these files, and never overwrites one that already exists:

- `recite.project.toml`, the project manifest. It names one scene (`start`), the compiled asset it
  builds into, and the block it begins at.
- `src/main.recite`, the scene's script.
- `tests/start.toml`, a fixture that supplies the choice selection for headless runs.
- `.gitignore`, which keeps the `build/` folder out of version control.
- `README.md`, the commands that check and rebuild the project, for whoever owns it next, people and
  coding agents alike. A folder that already has a README keeps its own.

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
:: start default speaker=innkeeper
# Change the words freely; keep each @id so translations and saves stay attached.

> @greeting
  Kitchen's nearly shut, but there's stew left if you don't mind it thick.

? @order_stew
  I'll take a bowl, thanks.
  -> serve_stew

? @decline_stew
  I ate on the road, thanks.
  -> END

:: serve_stew speaker=innkeeper

> @pour_bowl
  Grab a stool by the hearth. Bread's included, and I won't charge you for the spoon.

-> END
```

- `::` starts a block. `default` marks the block a compiled asset starts from when nothing names
  another, and `speaker=innkeeper` gives every line in the block a speaker unless a line says
  otherwise. The manifest lists the speakers that take part in the scene.
- `>` is a line, with its text indented beneath it.
- `?` is a choice the player can take, and `->` says where it goes: another block, or `END`.
- `@greeting` and the other `@` names are stable IDs. Localisation, saves and tests key on them, so
  keep an ID when you edit its text.

## Change it

Add a line to the `serve_stew` block, above its `-> END`, without an ID:

```recite
>
  If you want seconds, just knock on the hatch.
```

`recite validate` checks the project's sources without running anything:

```text
error[RECITE_ID001]: line header must include a stable line id
   --> src/main.recite:20:1
   |
20 | >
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

The new line's header now ends with a generated ID such as `@hmjvbc8`. Yours will differ: IDs are
generated fresh, which makes a clash with an ID added on another branch unlikely.

The language server offers the same fix in your editor. While you write, `recite watch .` rebuilds
the project's asset each time you save and reports problems as they appear.

## Run it headlessly

A game, or a test, runs the compiled asset. Rebuild it at the path the manifest names:

```bash
recite compile
```

The fixture in `tests/start.toml` names the scene to run and lists the choices to take, by ID, in
the order the scene is played:

```toml
[dialogue]
scene = "start"
choices = ["order_stew"]
```

```bash
recite run
```

```text
INNKEEPER  Kitchen's nearly shut, but there's stew left if you don't mind it thick.  greeting
choose
     >  1  I'll take a bowl, thanks.  order_stew
        2  I ate on the road, thanks.  decline_stew
INNKEEPER  Grab a stool by the hearth. Bread's included, and I won't charge you for the spoon.  pour_bowl
           If you want seconds, just knock on the hatch.  hmjvbc8
end        end of the conversation
```

With nothing named, `run` plays the scene's asset with the project's one fixture. Once a project has
several, name the ones you want: `recite run build/main.recitec --fixture tests/start.toml`. A
speaker's name appears when the speaker changes. The same fixture gives the same run every time. If
a fixture is missing a choice or a condition, `run` fails and says which prompt or condition needs
one. `recite trace` prints the run as structured JSON for snapshot tests and CI, and `recite
coverage` reports which lines and choices the project's fixtures reach:

```bash
recite coverage
```

```text
build/main.recitec from 1 fixture, starting at start
  tests/start.toml: completed in 5 steps
blocks: 2 of 2 entered
lines: 3 of 3 delivered
choices: 1 of 2 selected, 1 more offered
branch arms: 0 of 0 taken; arms are named by source location and move when the source above them changes

not reached by these fixtures:
  choice @decline_stew at src/main.recite:11:1, offered but not selected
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
