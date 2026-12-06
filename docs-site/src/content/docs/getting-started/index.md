---
title: Getting started
description: Install Recite, write a scene, and run it before connecting a game engine.
---

Start with a small scene you can read in full. You will create a project, play it, give a new line a
stable ID, and run the scene headlessly from a fixture.

1. [Install Recite](/getting-started/install/): the CLI, the language server, and Writer if you want
   it.
2. [Set up your editor](/getting-started/editors/), if you want diagnostics as you type.
3. [Create a project and play its first scene](/getting-started/first-scene/).
4. [Run the complete example](/examples/headless-cli/) to work with a schema, conditions, effects,
   localisation, and traces.
5. [Connect an engine](/adapters/) when you are ready to present the scene in Bevy, Godot, or Unity.

For regular editing, follow the [authoring workflow](/guides/authoring-loop/). It covers the path
from source changes and diagnostics to compiled assets and engine refresh.

If you already have dialogue in another format, read the [migration notes](/migration/) before
converting a project. Each importer documents what it can preserve and what needs manual work.
