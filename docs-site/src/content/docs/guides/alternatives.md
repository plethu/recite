---
title: Choosing dialogue tools
description: How Recite compares with Ink, articy:draft, Yarn Spinner and other dialogue tools, and where each fits better.
---

## How Recite works

Your game keeps its own state. A script asks it questions and makes typed requests of it, and your
schema says which questions and requests exist. Recite checks every scene against that schema before
anyone plays, so a broken jump or an effect the game doesn't handle fails the build.

Every line and choice has an `@` ID separate from its wording. Translations, voice takes and saves
follow the ID, so rewriting a line doesn't lose them.

You can write in Writer, Recite's desktop app, without touching the source, or in your own editor
through the language server. Scenes run in Bevy, Godot and Unity, or from Rust or C. Recite was
designed with coding agents in mind too: the CLI reports in JSON, and runs repeat exactly.

Every release candidate opens a 50,000-line generated project in Writer and fails if opening,
searching or typing gets slow. The [benchmarks](/reference/benchmarks/) page has the details.

## Large, reactive games

Big RPGs gate dialogue on flags, skills, quests and relationships that the game owns. Recite works
the same way, and the schema keeps the two in step.

Recite doesn't pick dialogue for you. Topic lists and rule-matched barks are your game's job: it
chooses a scene, and Recite plays it.

## Compared with other tools

### Ink

[Ink](https://www.inklestudios.com/ink/) is mature, quick to write in, and has shipped in many
games. An Ink story keeps its own variables, and its lines have no built-in IDs. `recite import`
converts knots, lines, diverts and choices ([Ink imports](/migration/ink/)).

### articy:draft X

[articy:draft X](https://www.articy.com/) is a commercial visual tool with a database of characters
and items, and plugins for Unity and Unreal. Disco Elysium was written in it. Projects are shared
over Subversion or Perforce rather than as plain text in Git. There's no articy importer yet.

### Yarn Spinner

[Yarn Spinner](https://docs.yarnspinner.dev/) is open source, plain text, mature and widely shipped,
with stable `#line:` IDs. Its scripts can set variables; Recite's can't
([Yarn Spinner imports](/migration/yarn-spinner/)).

### Dialogue Manager and Dialogic

[Dialogue Manager](https://dialogue.nathanhoad.net/) and [Dialogic](https://docs.dialogic.pro/) live
inside Godot's editor, which is simpler if you only use Godot. Dialogue Manager is the closest to
Recite here ([Godot notes](/migration/manual/#dialogue-manager)).

### Dialogue System for Unity

[Dialogue System for Unity](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html)
also handles UI, quests and sequencing. Recite handles only dialogue
([Unity notes](/migration/manual/#dialogue-system-for-unity)).

### Clyde and Twine

[Clyde](https://github.com/viniciusgerevini/clyde) migrates by hand
([Clyde notes](/migration/manual/#clyde)). `recite import` converts Twee passages and links
([Twee imports](/migration/twee/)).

## Where Recite isn't the right choice yet

- There's no Unreal adapter.
- Recite hasn't shipped in a commercial game.
- Writer is a preview, and its downloads aren't signed.
- The editor extensions aren't on the marketplaces yet.

## Try one conversation

Move one hard scene from your project, with a conditional choice, a game action, a save point and
some translated text. Run it against fixtures, then play it in your engine, and see how editing,
reviewing and catching mistakes feel day to day.
