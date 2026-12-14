---
title: Choosing dialogue tools
description: How Recite differs from Ink, articy:draft, Yarn Spinner and other dialogue tools, where each fits better, and how to try Recite on your own project.
---

Dialogue tools mostly differ in where a story's state lives, when mistakes get caught and where the
writing happens. Here's where Recite stands on each and how that compares with other tools,
including where Recite isn't the right choice yet.

## What Recite is built around

### State stays in your game

A script asks your game questions, like whether the player has a pass or what the lift is doing, and
makes typed requests of it, like opening an airlock or playing a voice take. Your game answers and
decides what happens. Scripts never set variables or call engine code.

### Checks before anyone plays

Your project's schema declares the speakers, conditions and effects your game supports. With no
engine running, `recite validate` checks every scene against it and catches a jump to a block that
doesn't exist, an effect the game doesn't define or a `:match` that misses a case. Fixtures run
scenes headlessly and coverage reports which branches they reach. `recite save impact` shows which
players' saves a change would affect. You can run all of it in CI.

### Stable IDs for lines and choices

Every line and choice has an `@` ID separate from its wording. Translations, voice takes and saves
are keyed on that ID, so rewriting a line leaves them attached. Writer and `recite id assign` hand
out new IDs so nobody has to invent them, and `recite id check --since` fails a build that drops
one. `recite catalog status` and `recite recording status` show which lines need translating or
recording again.

### Writer, editors, engines and agents

In Writer, Recite's desktop app, you can write and arrange scenes without touching the source. You
add beats, lines and replies, pick speakers, set where each reply leads and follow the branches on a
map. The language server brings the same checks to VS Code, Neovim, Zed and Helix. Scenes run in
Bevy, Godot and Unity, or from Rust or C.

Unlike the other tools here, Recite was designed with coding agents in mind, so it suits working
with one as well as writing every line by hand. Commands can print structured JSON, and every
diagnostic has a stable code that `recite explain` expands. Runs and traces repeat exactly, and
`recite new` writes a README with the commands that check and rebuild the project.

### Plain text and open source

Scenes are plain text that you diff, review and merge in Git. Recite is free and open source under
MIT or Apache-2.0, and `recite import` brings in stories from Ink, Yarn Spinner, Twee, JSON and CSV.

## Large, reactive games

In a big RPG, flags, skills, quests and relationships decide which lines and replies a player sees.
Studios have mostly kept that state in the game and written dialogue in their own tools or
articy:draft. Recite makes the same split, and because the schema checks every condition and effect,
dialogue can't drift from the game without breaking the build.

Recite is tested at that size. For every release candidate, a test opens Writer's real window on a
generated project of 5,000 blocks and 50,000 lines, about half a million words across 20 files. It
times what a person waits for: opening the project, switching scenes, searching and seeing each
keystroke on screen. Each timer stops when the accessibility tree shows the result, which is also
when a screen reader could announce it. The release fails if any of those timings, or Writer's
memory use across repeated edits, goes over its budget. Pull requests that change the compiler,
runtime, language server or Writer are compared with their base for instruction counts and heap use.
The benchmark suite also includes generated projects of up to a million words
([Benchmarks](/reference/benchmarks/)).

[Team workflow](/guides/team-workflow/) covers splitting a project between writers, translators and
programmers in Git; [Patching a shipped game](/guides/patching-saves/) explains how to check an
update against saved games before release.

Two things are left to your game. Recite doesn't have a topic list filtered by conditions, or barks
matched against rules: your game picks which scene to start, and Recite plays it. And there's no
database of characters, items and places like articy's; the schema declares only what scripts refer
to.

## Compared with other tools

### Ink

[Ink](https://www.inklestudios.com/ink/) is inkle's scripting language, and comes with the Inky
editor and runtimes for Unity and other engines. Its weave syntax is quick to write in. It's mature,
has a large community and has shipped in many games.

An Ink story keeps its own variables and visit counts and saves them as part of the story. In
Recite, that state stays in your game, and every condition and effect is checked against your
schema. Ink lines have no built-in IDs, so teams localising Ink usually add them as tags; Recite
gives every line and choice an ID.

`recite import` converts knots, plain lines, diverts and choices ([Ink imports](/migration/ink/)).

### articy:draft X

[articy:draft X](https://www.articy.com/) is a commercial visual tool for narrative design. It has
flow diagrams, scripted conditions and instructions, localisation, plugins for Unity and Unreal, and
a database of characters, items and places. Disco Elysium was written in it.

articy keeps a project in its own files, and teams share it through articy's multi-user mode over
Subversion or Perforce, locking the parts they're working on. Recite scenes are plain text that you
diff, review and merge in Git, and check in CI. articy's visual toolset is much larger than
Writer's, and Recite has no Unreal adapter.

There's no articy importer.

### Yarn Spinner

[Yarn Spinner](https://docs.yarnspinner.dev/) is an open-source, plain-text dialogue language. It
has a VS Code extension with a graph view and integrations for Unity, Godot and other engines. It's
mature and used in many shipped games. Lines can carry stable `#line:` IDs for localisation, and the
game can hold variables through its own storage.

Yarn scripts set variables with `<<set>>` and call game commands by name. Recite scripts can't set
state at all, and every condition and effect they use is declared in the schema and checked before
the game runs.

`recite import` converts nodes, lines and static jumps
([Yarn Spinner imports](/migration/yarn-spinner/)).

### Dialogue Manager and Dialogic

[Dialogue Manager](https://dialogue.nathanhoad.net/) is a Godot-native editor and runtime that reads
state from your game and uses Godot's translations, which makes it the closest to Recite here.
[Dialogic](https://docs.dialogic.pro/) is a visual timeline editor for Godot that comes with
characters, portraits and UI. For a Godot-only project that wants to stay in the Godot editor,
either is simpler. Recite runs in Godot too, but compiles outside any engine and checks scenes
against a schema in CI.

Migration is manual ([Godot notes](/migration/manual/#dialogue-manager)).

### Dialogue System for Unity

[Dialogue System for Unity](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html)
is a commercial suite covering conversations, UI, quests, sequencing and many integrations, and it
does much more of the game for you. Recite handles dialogue only; your game keeps its UI, quests and
sequencing.

Migration is manual ([Unity notes](/migration/manual/#dialogue-system-for-unity)).

### Clyde and Twine

[Clyde](https://github.com/viniciusgerevini/clyde) is a dialogue language with branching,
translations and hooks for variables and events; migration is manual
([Clyde notes](/migration/manual/#clyde)). Twine stories are passages and links with story-format
scripting; `recite import` converts Twee passages and links, and story-format code stays behind
([Twee imports](/migration/twee/)).

## Where Recite isn't the right choice yet

- There's no Unreal adapter.
- Recite is newer than every tool above and hasn't shipped in a commercial game.
- Writer is a preview: its downloads aren't signed yet, and it hasn't been tested by hand with
  assistive technology on every platform.
- The editor extensions aren't on the marketplaces yet.

The [support notes](/reference/support/) say what's tested on which platforms.

## Try one conversation

Pick one scene from your project with the hardest parts to move: a conditional choice, a game
action, a save point and some translated text. Keep the original project intact while you test.

Write down the behaviour you need to keep. Either import the scene and read the import report, or
write a small version of it in Recite, then declare the game's operations as typed effects in a
schema. Run the scene against fixtures and compare its traces with the paths you expect.

Then play it in your engine. Headless traces check traversal and effect requests; playing shows
whether your UI, input, timing and save flow feel right. Compare how it feels day to day to edit
that scene, catch a mistake, review a diff and wire it into your game.
