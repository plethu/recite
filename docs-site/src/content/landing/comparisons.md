## Ink

- [Ink](https://www.inklestudios.com/ink/) is inkle's scripting language, shipped in many narrative
  games.
- An Ink story keeps its own variables. In Recite, state stays in your game.
- Ink lines have no built-in IDs. Every Recite line has a stable ID for translations, voice and
  saves.
- `recite import` converts Ink stories ([Ink imports](/migration/ink/)).

## articy:draft X

- [articy:draft X](https://www.articy.com/) is a commercial visual editor with Unity and Unreal
  plugins. Disco Elysium was written in it.
- Its projects are shared over Subversion or Perforce. Recite scenes are plain text you review and
  merge in Git.
- Recite checks every scene in CI, and Writer gives writers a GUI over the same files.
- There's no articy importer yet.

## Yarn Spinner

- [Yarn Spinner](https://docs.yarnspinner.dev/) is open source and widely shipped, with plain-text
  scripts and `#line:` IDs.
- Yarn scripts set their own variables. Recite scripts ask your game questions and leave its state
  alone.
- Yarn commands are interpreted at runtime. Recite effects are typed and checked against your schema
  before the game runs.
- `recite import` converts Yarn projects ([Yarn Spinner imports](/migration/yarn-spinner/)).

## Godot plugins

- [Dialogue Manager](https://dialogue.nathanhoad.net/), [Dialogic](https://docs.dialogic.pro/) and
  [Clyde](https://github.com/viniciusgerevini/clyde) are dialogue plugins for Godot.
- Their scripts keep or change game state themselves. Recite's requests are typed and checked.
- Recite runs the same way in Bevy and Unity, so your dialogue survives a change of engine.
- Scripts move over by hand ([Godot notes](/migration/manual/#dialogue-manager),
  [Clyde notes](/migration/manual/#clyde)).

## Dialogue System for Unity

- [Dialogue System for Unity](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html)
  is a commercial Unity asset that also covers UI, quests, sequencing and saves.
- Recite handles only dialogue, runs in Bevy and Godot as well as Unity, and fits beside the UI and
  quest code you already have ([Unity notes](/migration/manual/#dialogue-system-for-unity)).

## Twine

- [Twine](https://twinery.org/) is an open-source editor for branching hypertext stories, with Twee
  as its text format.
- A Twine story is a web page that keeps its own state. Recite scenes run inside your game, which
  keeps the state.
- `recite import` converts Twee passages and links ([Twee imports](/migration/twee/)).
