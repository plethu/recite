---
title: Migration
description: Evaluate existing dialogue projects and move them into Recite.
---

Start small: convert one conversation, timeline, node, or data file first, validate it headlessly,
and verify how it fits your game before touching the rest of your project.

## Tool support

| Source format                 | Automated importer               | Scope                                                              | Guide                                                              |
| ----------------------------- | -------------------------------- | ------------------------------------------------------------------ | ------------------------------------------------------------------ |
| **JSON &amp; CSV**            | `recite import --from json\|csv` | Flat object arrays or headered tables via field mapping            | [JSON and CSV](/migration/json-csv-engine-native/)                 |
| **Recite JSON**               | `recite import`                  | Projects from `recite export --to json`                            | [Exporting to JSON](/migration/exporting-json/#importing-it-again) |
| **Ink**                       | `recite import --from ink`       | Knots, choices, gathers, conditions, variables, visit counts, tags | [Ink](/migration/ink/)                                             |
| **Yarn Spinner**              | `recite import --from yarn`      | Nodes, options, conditions, commands, markup, translations         | [Yarn Spinner](/migration/yarn-spinner/)                           |
| **Twine**                     | `recite import --from twee`      | SugarCube and Harlowe passages, links, conditions, variables       | [Twine](/migration/twee/)                                          |
| **articy:draft X**            | `recite import --from articy`    | Manifest/package JSON, straight-line dialogue and localisation     | [articy:draft X](/migration/articy/)                               |
| **Dialogue System for Unity** | Manual                           | Conversations, Lua conditions, sequencer commands                  | [Manual migrations](/migration/manual/#dialogue-system-for-unity)  |
| **Dialogue Manager (Godot)**  | Manual                           | Cues, responses, mutations, tags                                   | [Manual migrations](/migration/manual/#dialogue-manager)           |
| **Dialogic (Godot)**          | Manual                           | Timeline labels, choices, signals, character staging               | [Manual migrations](/migration/manual/#dialogic)                   |
| **Clyde**                     | Manual                           | Blocks, options, variables, events                                 | [Manual migrations](/migration/manual/#clyde)                      |

Start with [importing a project](/migration/importer-boundaries/) to see how `recite import` reports
what carries over, what's skipped and how IDs are kept before it writes a project.

You can also [export a project](/migration/exporting/) to Ink, Twine, Yarn Spinner or JSON.

## Source-to-Recite mapping

| Existing concept                       | Recite equivalent                                              | Needs manual review                                     |
| -------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------- |
| Conversations, knots, nodes, timelines | Blocks (`:: name`) and targets (`-> block` / `-> END`)         | Cross-file routing and default entry blocks             |
| Dialogue lines and choices             | Lines (`>`) and choices (`?`) with stable `@id`                | Text-derived translation IDs that drift on edit         |
| Speaker names                          | Structured `speaker=` headers                                  | Inline `Speaker: text` prose or missing schema speakers |
| Portraits, tags, camera hints          | Ordered schema-checked metadata                                | Engine-specific timelines, typewriter FX, UI panels     |
| State checks &amp; flags               | Pure schema-declared conditions (`:if`, `:match`, `requires=`) | Random, saliency, visit-count, or history rules         |
| Scripted game actions &amp; mutations  | Typed effects (`! immediate \| deferred \| blocking`)          | Any inline code executed directly by dialogue           |

## Target shape

```recite
:: supply_locker default speaker=hollis

:if night_shift()
  > mood=dry @locker_night
    Grab a spare battery from the shelf. The ridge path gets dark fast after nine.
:else
  > mood=casual @locker_day
    Pick one from the rack before you head up the trail. Budget won't stretch to both.

? @pick_radio
  I'll take the spare radio.
  -> give_radio

? @pick_binoculars
  Give me the field glasses.
  -> give_binoculars

:: give_radio speaker=hollis
! deferred grant_item(handheld_radio)
> @locker_radio
  Channel four is open if the weather turns.
-> END

:: give_binoculars speaker=hollis
! deferred grant_item(field_glasses)
> @locker_glasses
  Focus ring sticks a little, but the lenses are clean.
-> END
```

Validate and compile your migrated slice before wiring it into an engine:

```sh
recite validate dialogue/migrated/*.recite
recite compile --output build/dialogue.recitec dialogue/migrated/*.recite
```

## Related docs

- [Inspecting an import](/migration/importer-boundaries/)
- [Source Format](/reference/source-format/)
- [CLI](/reference/cli/)
