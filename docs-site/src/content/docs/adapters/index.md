---
title: Engine adapters
description: Use Recite dialogue in Bevy, Godot, or Unity.
---

Recite compiles dialogue to `.recitec` assets. The adapters load those assets, deliver lines and
choices, and pass effect requests to your game. Conditions query game state; game code carries out
effects.

Choose the [Bevy](/adapters/bevy/), [Godot](/adapters/godot/), or [Unity](/adapters/unity/) guide
for setup. The [authoring walkthrough](/adapters/authoring/) covers editing, diagnostics, watch
builds, and refreshing an asset while a dialogue is running.

All three adapters keep an active dialogue on the revision it started with. A successful asset
refresh is available to the next session. Compiled assets and saved sessions carry Recite
identities; engine paths and asset handles do not replace those compatibility checks.

Recite is preparing for its first release. Each package README lists its tested engines, platforms
and checks.
