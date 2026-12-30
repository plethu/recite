---
title: "Engine plugins"
order: 5
---

- Your dialogue isn't tied to one engine, unlike engine-specific plugins such as
  [Dialogue Manager](https://dialogue.nathanhoad.net/), [Dialogic](https://docs.dialogic.pro/) and
  [Clyde](https://github.com/viniciusgerevini/clyde) for Godot, or
  [Dialogue System for Unity](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html).
  The same scripts run in Bevy, Godot, Unity, JavaScript, Rust and
  [anything that can call C](/adapters/c/).
- Recite handles dialogue and leaves UI, quests and sequencing to the systems you already have. It
  hands your save system the conversation's position to store.
- Scripts ask your game for what they need and request changes by name, checked before you build,
  instead of reading and changing engine state directly.

See [Writing reactive RPG dialogue](/guides/reactive-rpg-dialogue/) for a Bevy host that resolves a
skill check and lets players reread the conversation.

Coming from an engine plugin? There's no importer for these formats, so the
[manual migration notes](/migration/manual/) walk through moving scripts over by hand.
