---
title: "Engine plugins"
order: 5
---

- Your dialogue isn't tied to one engine, unlike engine-specific plugins such as
  [Dialogue Manager](https://dialogue.nathanhoad.net/), [Dialogic](https://docs.dialogic.pro/) and
  [Clyde](https://github.com/viniciusgerevini/clyde) for Godot, or
  [Dialogue System for Unity](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html).
  The same scripts run in Bevy, Godot, Unity and anything that can call Rust or C.
- Recite handles dialogue and leaves UI, quests, sequencing and saves to the systems you already
  have.
- Scripts ask your game for what they need and request changes by name, checked before you build,
  instead of reading and changing engine state directly.

Coming from an engine plugin? There's no importer for these formats, so the
[manual migration notes](/migration/manual/) walk through moving scripts over by hand.
