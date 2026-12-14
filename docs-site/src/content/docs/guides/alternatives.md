---
title: Choosing dialogue tools
description: How Recite compares with Ink, articy:draft, Yarn Spinner and other dialogue tools.
---

## How Recite works

Your game keeps its own state, like flags, skills, quests and relationships. A schema lists the
questions a script can ask and the typed requests it can make. Recite checks every scene against
that schema. A broken jump or an effect the game doesn't handle fails the build.

Recite doesn't pick which scene to play. Topic lists and rule-matched barks stay in your game.

Every line and choice has an `@` ID separate from its wording. Translations, voice takes and saves
use that ID, so rewriting a line won't lose them.

You can edit scenes in Writer (Recite's desktop app) without opening the source files, or work in
your own editor using the language server. Scenes run in Bevy, Godot and Unity, or from Rust or C.
Recite was designed with coding agents in mind as well, so the CLI prints structured JSON, `recite
explain` expands its stable diagnostic codes, and the same run always gives the same result.

Every release candidate is tested on a 50,000-line generated project in Writer and fails if opening,
searching or typing gets slow. The [benchmarks](/reference/benchmarks/) page has the details.

## Compared with other tools

### Ink

[Ink](https://www.inklestudios.com/ink/) has shipped in many games. Ink stories keep their own
variables and don't have built-in line IDs. `recite import` converts knots, lines, diverts and
choices ([Ink imports](/migration/ink/)).

### articy:draft X

[articy:draft X](https://www.articy.com/) is a commercial visual tool with a database of characters
and items, plus plugins for Unity and Unreal. Disco Elysium was written in it. Projects are shared
over Subversion or Perforce, while Recite scenes are plain text in Git. There's no articy importer
yet.

### Yarn Spinner

[Yarn Spinner](https://docs.yarnspinner.dev/) is open source and widely shipped. It uses plain text
files with stable `#line:` IDs. Yarn Spinner scripts can set variables, while Recite scripts can't.
See [Yarn Spinner imports](/migration/yarn-spinner/) if you're moving from it.

### Dialogue Manager and Dialogic

[Dialogue Manager](https://dialogue.nathanhoad.net/) and [Dialogic](https://docs.dialogic.pro/) run
inside Godot's editor, which is a simpler setup if you only use Godot. Dialogue Manager is the
closest to Recite ([Godot notes](/migration/manual/#dialogue-manager)).

### Dialogue System for Unity

[Dialogue System for Unity](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html)
handles UI, quests and sequencing as well as dialogue. Recite only handles dialogue
([Unity notes](/migration/manual/#dialogue-system-for-unity)).

### Clyde and Twine

There's no importer for [Clyde](https://github.com/viniciusgerevini/clyde), so you migrate scripts
by hand ([Clyde notes](/migration/manual/#clyde)). For Twine, `recite import` converts Twee passages
and links ([Twee imports](/migration/twee/)).

## Where Recite isn't the right choice yet

- There's no Unreal adapter.
- Recite hasn't shipped in a commercial game.
- Writer is a preview with unsigned downloads.
- The editor extensions aren't on the marketplaces yet.

## Try it on one scene

Move one hard scene from your project—one with a conditional choice, a game action, a save point and
some translated text. Run it against fixtures, then play it in your engine.
