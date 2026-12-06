---
title: Choosing dialogue tools
description: Compare authoring and integration approaches, then test a small part of your own project.
---

Recite 0.2 is an early release; check the [support notes](/reference/support/) before committing a
production project.

## When Recite fits

Recite is built for teams that want plain-text dialogue in version control, schema-checked builds in
CI before anyone opens the game engine, stable line/choice IDs that survive rewrites, and a strict
boundary between narrative traversal and game code.

Because Recite owns traversal and leaves presentation, game state, effect handling, and save storage
to your game, adopting it requires wiring an adapter rather than dropping in a pre-built UI.
Recite's standalone workbench (Writer) is source-first—a general visual node editor is outside v1.

## Comparing approaches

These notes compare authoring and integration models rather than runtime benchmarks:

| Tool                                                                                                              | Authoring &amp; runtime model                                                             | Key difference from Recite                                                                                              | Importer &amp; migration guide                                                 |
| ----------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| [**Ink**](https://www.inklestudios.com/ink/)                                                                      | Narrative weave language + Inky; scripts own story state, variables, and visit history.   | Recite separates game state from dialogue and checks every condition/effect against a schema in CI.                     | Small knot, divert, and choice subset ([Ink notes](/migration/ink/)).          |
| [**Yarn Spinner**](https://docs.yarnspinner.dev/)                                                                 | Plain-text scripts with variables, expressions, and engine-bound commands.                | Recite forbids inline state mutation and validates all conditions, effects, and targets headlessly.                     | Plain nodes, lines, and static jumps ([Yarn notes](/migration/yarn-spinner/)). |
| [**Dialogue Manager**](https://dialogue.nathanhoad.net/)                                                          | Godot-native editor with stateless runtime and built-in Godot translations.               | Closest in keeping state in the host; Recite adds engine-independent compilation, schemas, and CI coverage/save checks. | Manual ([Godot notes](/migration/manual/#dialogue-manager)).                   |
| [**Dialogic**](https://docs.dialogic.pro/)                                                                        | Godot visual/text timeline editor bundled with characters, portraits, and UI.             | Dialogic ships presentation and timelines; Recite stays presentation-agnostic.                                          | Manual ([Dialogic notes](/migration/manual/#dialogic)).                        |
| [**Dialogue System for Unity**](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html) | Full Unity suite covering conversations, UI, quests, sequencing, and engine integrations. | Recite handles dialogue traversal and typed requests only; UI, quests, and sequencing stay in your game.                | Manual ([Unity notes](/migration/manual/#dialogue-system-for-unity)).          |
| [**Clyde**](https://github.com/viniciusgerevini/clyde)                                                            | Dialogue language with branching, translations, and variable/event hooks.                 | Recite enforces typed schemas, stable `@` IDs, and deterministic save resume across patches.                            | Manual ([manual migration](/migration/manual/#clyde)).                         |
| **Twee / Twine**                                                                                                  | Passage-based hypertext with story-format scripting (SugarCube, Harlowe, etc.).           | Recite imports static passages and links only; story formats and HTML presentation are separate.                        | Static passages and links ([Twee notes](/migration/twee/)).                    |

## Try one conversation

Pick a single scene from your project that contains the hardest parts to move: a conditional choice,
a game action, a save point, and some translated text. Keep the original project alongside while you
test.

Write down the behaviour you need to preserve. Convert the supported source (or author a small
native version), inspect every importer report, and declare game operations as typed effects in a
schema. Run the scene against fixtures and compare its traces with the intended paths.

Test it in your engine too—headless traces check traversal and effect requests, while engine play
shows whether your UI, input, timing, and save flow feel right for players. Compare the day-to-day
cost of editing that scene, catching a mistake, reviewing a diff, and integrating it into your game.
That will tell you far more than a feature checklist.
