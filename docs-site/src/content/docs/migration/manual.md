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
Conversation: Gate
Guard: Papers?
Player Response: Here they are.
Condition: Variable["HasPass"] == true
Sequence: SetActive(Gate,true)
```

### After

```recite
:: gate_check default
> speaker=guard @gate_001
  Papers?

? requires=(has_pass(player)) @gate_show_pass
  Here they are.
  -> open_gate

:: open_gate
! blocking set_gate_open(town_gate)
> speaker=guard @gate_002
  Go on.
-> END
```

## Dialogue Manager

Replace `$>` mutations with declared effects, and model randomised lines as explicit host-selected
branches. Inline waits, typewriter speed tags, concurrent lines, balloons, and autoloads stay in
Godot. References: [Dialogue Manager docs](https://dialogue.nathanhoad.net/) and
[conditions &amp; mutations](https://github.com/nathanhoad/godot_dialogue_manager/blob/main/docs/Conditions_Mutations.md).

### Before

```text
~ start
Guide: Take this lantern.
$> Inventory.add_item("lantern")
- Thanks => end

~ end
Guide: Keep it lit.
=> END
```

### After

```recite
:: start default
> speaker=guide @start_001
  Take this lantern.
! blocking grant_item(lantern)
? @start_thanks
  Thanks.
  -> end

:: end
> speaker=guide @end_001
  Keep it lit.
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
label Start
Mira: The lift is offline.
- Try the switch
    do PowerPanel.try_switch()
    jump Check

label Check
if {Power.online}:
    Mira: That worked.
```

### After

```recite
:: start default
> speaker=mira @lift_001
  The lift is offline.
? @lift_try_switch
  Try the switch.
  -> check

:: check
! blocking try_switch(power_panel)
:if power_online()
  > speaker=mira @lift_002
    That worked.
-> END
```

## Clyde

Clyde line `$id` markers map cleanly to Recite `@id` fields, while Clyde `{ set ... }` variable
writes and `trigger` events map to typed Recite effects and schema conditions. Once-only `*` options
and shuffle/cycle variations need explicit host condition queries, since Recite keeps visit state in
your game.

### Before

```text
== start
Guide: Take this lantern. $start_001
{ trigger give_lantern }
* Thanks -> end

== end
Guide: Keep it lit. $end_001
```

### After

```recite
:: start default
> speaker=guide @start_001
  Take this lantern.
! blocking give_lantern()
? @start_thanks
  Thanks.
  -> end

:: end
> speaker=guide @end_001
  Keep it lit.
-> END
```
