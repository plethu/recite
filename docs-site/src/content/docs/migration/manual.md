---
title: Manual migrations
description: Map Dialogue System for Unity, Dialogue Manager, Dialogic, and Clyde into Recite.
---

These tools have no automatic Recite importer. Keep your existing project alongside, migrate one
representative conversation first, and verify it with [testing dialogue](/guides/testing-dialogue/)
before expanding. Matching text does not mean traversal, timing, or saves match—engine UI,
sequencing, and game state stay in your game code.

| Recite           | Dialogue System for Unity | Dialogue Manager (Godot) | Dialogic (Godot)         | Clyde                     |
| ---------------- | ------------------------- | ------------------------ | ------------------------ | ------------------------- |
| **Block (`::`)** | Conversation              | Cue (`~ name`)           | Timeline / `label`       | `== block`                |
| **Line (`>`)**   | Dialogue entry (`Actor`)  | `Speaker: text`          | Character line           | `Speaker: text` (`$id`)   |
| **Choice (`?`)** | Player response           | `- Response => target`   | `- Choice`               | `*` / `+` option          |
| **Condition**    | Pure Lua condition        | `if` condition           | `if {Var}:`              | `{ var }` conditional     |
| **Effect (`!`)** | Sequencer / Lua trigger   | `$> mutation`            | `do` / signal event      | `{ set ... }` / `trigger` |
| **Metadata**     | Custom fields / tags      | `[#tag]`                 | Staging / portrait hints | `#tag`                    |

## Dialogue System for Unity

Split quest/custom fields into descriptive metadata versus host-queried conditions. Pure Lua
conditions become schema conditions; sequencer commands and Lua triggers become typed effects
(blocking where dialogue must wait). Unity prefabs, triggers, cameras, and UI panels stay in Unity.
References: Pixel Crushers 2.x
[manual](https://www.pixelcrushers.com/dialogue_system/manual2x/html/getting_started.html),
[conditions](https://www.pixelcrushers.com/dialogue_system/manual2x/html/trigger_conditions.html),
and
[sequencer](https://www.pixelcrushers.com/dialogue_system/manual2x/html/_sequencer_command_animation_8cs.html).

### Before

```text
Conversation: GuildHall
Doorman: Name's not on the list, friend.
Player Response: I've got the guildmaster's seal right here.
Condition: Variable["HasGuildSeal"] == true
Sequence: SetActive(HallDoor,true)
```

### After

```recite
:: guild_door default speaker=doorman
> @door_halt
  Name's not on the list, friend.

? requires=(has_item(guildmaster_seal)) @door_show_seal
  I've got the guildmaster's seal right here.
  -> admit_guest

:: admit_guest speaker=doorman
! blocking unlock_door(guild_hall)
> @door_welcome
  Ah, my apologies. Straight through, and the wine's better at the far table.
-> END
```

## Dialogue Manager

Replace `$>` mutations with declared effects, and model randomised lines as explicit host-selected
branches. Inline waits, typewriter speed tags, concurrent lines, balloons, and autoloads stay in
Godot. References: [Dialogue Manager docs](https://dialogue.nathanhoad.net/) and
[conditions &amp; mutations](https://github.com/nathanhoad/godot_dialogue_manager/blob/main/docs/Conditions_Mutations.md).

### Before

```text
~ tonic
Herbalist: Drink this before you cross the bog.
$> Inventory.add_item("marsh_tonic")
- Tastes awful, doesn't it? => aftertaste

~ aftertaste
Herbalist: Like boiled boots. Works, though.
=> END
```

### After

```recite
:: tonic default speaker=herbalist
> @tonic_offer
  Drink this before you cross the bog.
! blocking grant_item(marsh_tonic)
? @tonic_ask_taste
  Tastes awful, doesn't it?
  -> aftertaste

:: aftertaste speaker=herbalist
> @tonic_taste
  Like boiled boots. Works, though.
-> END
```

## Dialogic

Review timeline indentation and event grouping by hand; move character resources, portrait
animations, signal listeners, and autoloads into Godot code. References: Dialogic 2
[timeline syntax](https://docs.dialogic.pro/timeline-text-syntax.html),
[variables](https://docs.dialogic.pro/variables.html), and
[signals](https://docs.dialogic.pro/dialogic-signals.html).

### Before

```text
label Hatch
Kestrel: The cargo hatch is jammed again.
- Give the lever a kick
    do Hatch.pull_lever()
    jump Result

label Result
if {Hatch.open}:
    Kestrel: Never argue with a good boot.
else:
    Kestrel: Still solid. We'll need oil, or a bigger boot.
```

### After

```recite
:: hatch default speaker=kestrel
> @hatch_jammed
  The cargo hatch is jammed again.
? @hatch_kick
  Give the lever a kick.
  -> result

:: result speaker=kestrel
! blocking pull_lever(cargo_hatch)
:if hatch_open()
  > @hatch_freed
    Never argue with a good boot.
:else
  > @hatch_stuck
    Still solid. We'll need oil, or a bigger boot.
-> END
```

## Clyde

Clyde line `$id` markers map cleanly to Recite `@id` fields, while Clyde `{ set ... }` variable
writes and `trigger` events map to typed Recite effects and schema conditions. Once-only `*` options
and shuffle/cycle variations need explicit host condition queries, since Recite keeps visit state in
your game. To test every visit in one run, give the fixture one value for each time the query is
checked. [Remember visits and topics](/guides/visit-history/) shows a hub with persistent history
and a fixture that returns to the same desk.

### Before

```text
== delivery
Courier: Parcel for the clockmaker, marked urgent. $parcel_001
{ trigger give_parcel }
* I'll drop it off on my way. -> thanks

== thanks
Courier: Don't shake it. It's been ticking since noon. $parcel_002
```

### After

```recite
:: delivery default speaker=courier
> @parcel_001
  Parcel for the clockmaker, marked urgent.
! blocking give_parcel()
? @parcel_accept
  I'll drop it off on my way.
  -> thanks

:: thanks speaker=courier
> @parcel_002
  Don't shake it. It's been ticking since noon.
-> END
```
