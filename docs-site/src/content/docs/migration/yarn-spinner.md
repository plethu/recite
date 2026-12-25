---
title: Yarn Spinner imports
description: What Yarn Spinner scripts become in Recite, and what to change by hand.
---

```sh
recite import bakery.yarn --output bakery
```

See [importing a project](/migration/importer-boundaries/) for previews and how files are written.

## Example

```text title="bakery.yarn"
title: Counter
---
Nadia: Fresh rye loaves, {$player_name}. #line:rye_offer
-> Buy one <<if has_coins(3)>> #line:buy
    <<take_coins 3>>
    Nadia: Mind your fingers. #line:mind
-> Leave #line:leave
    <<jump Street>>
Close the door! #line:door
===
title: Street
---
The bell rings behind you. #line:bell
===
```

A Recite choice jumps to a block, so the lines under an option become a block, and so do the lines
after the options:

```recite title="src/bakery.recite"
:: Counter default
> speaker=Nadia @rye_offer
  Fresh rye loaves, {player_name}.
  ? requires=(has_coins(3)) @buy
    Buy one
    -> Counter_3
  ? @leave
    Leave
    -> Street

:: Counter_2
> @door
  Close the door!
-> END

:: Counter_3
! blocking take_coins(3)
> speaker=Nadia @mind
  Mind your fingers.
-> Counter_2

:: Street
> @bell
  The bell rings behind you.
-> END
```

## Variables

In Recite, your game stores the variables. Dialogue reads one with a condition and changes it with
an effect:

| Yarn Spinner           | Recite                       |
| ---------------------- | ---------------------------- |
| `<<if $gold >= 3>>`    | `:if gold_at_least(3)`       |
| `<<if $met>>`          | `:if met()`                  |
| `<<set $gold -= 3>>`   | `! blocking change_gold(-3)` |
| `<<set $met to true>>` | `! blocking set_met(true)`   |

Add `--game unity`, `--game godot` or `--game typescript` to get the code for them too:

```sh
recite import bakery.yarn --game unity --output bakery
```

This writes a `DialogueState` class with your variables, their starting values, and a handler for
each condition and effect:

```csharp title="game/DialogueState.cs"
public long Gold = 5;

public void Attach(ReciteDialogueRunner runner)
{
    runner.AddCondition((GoldAtLeastCondition condition) => Gold >= condition.Value);
    // TODO: do `give_item` in your game.
    runner.AddEffect((GiveItemEffect effect, ReciteAck ack) =>
    {
        Todo("give_item");
        ack.Complete();
    });
```

Call `Attach` before you start the dialogue:

```csharp
state.Attach(runner);
runner.StartDialogue();
```

Your own functions and commands, such as `<<give_item>>`, are marked `TODO`. Until you write one,
dialogue that uses it logs a warning and carries on. Recite doesn't change this file again. Save the
variables with the player's game, because a dialogue save doesn't include them.

## How it maps

| Yarn Spinner               | Recite                                                                    |
| -------------------------- | ------------------------------------------------------------------------- |
| Node                       | Block. The dialogue starts at the first file's `Start`, or its first node |
| `Name:` before a line      | Speaker. `Captain Hale` becomes `Captain_Hale`, displayed as before       |
| `#line:` tag               | Line or choice ID                                                         |
| Other hashtags and headers | Metadata                                                                  |
| `<<if>>`                   | `:if`, or `requires=` on a choice                                         |
| `<<if tide() == "low">>`   | `:match`                                                                  |
| `<<command>>`              | `blocking` effect                                                         |
| `{$variable}`              | Placeholder, with its type from `<<declare>>`                             |
| `[plural]`                 | Plural line                                                               |
| `//` comment               | Comment                                                                   |

## What to change by hand

A node with any of these isn't imported, and the report lists each line to change. If another node
jumps to it, you get an empty block to fill in.

- `visited()`, `dice()` and Yarn Spinner's other built-in functions
- `<<once>>`, `<<detour>>`, `<<return>>`, `<<enum>>`, `when:` and `=>` line groups
- calculations, such as `{$gold + 1}` or `<<set $gold = $price * 2>>`, and comparisons between two
  variables
- `[select]` and `[ordinal]`

These import with a warning:

- Without `--game`, the value in a `<<declare>>` is left out, unless it's `0`, `false` or empty
  text. Set it in your game.
- Without `--game`, you're told about each variable whose name changes. `$playerName` becomes
  `player_name`.
- The `zero`, `two`, `few` and `many` texts in a `[plural]` are left out. A Recite source line has
  one text for 1 and one for every other count.
- If every option in a group has a condition and none is met, Yarn Spinner goes on to the next line.
  Recite waits for a choice, so add an option without a condition.

Node positions and colours are left out without a warning. Translations aren't imported.
