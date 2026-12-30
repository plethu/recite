---
title: Ink imports
description: What Ink stories become in Recite, and what to change by hand.
---

```sh
recite import bakery.ink --game unity
```

`--game` writes [the code for your game](#variables). Use `godot` or `typescript` instead of
`unity`, or leave `--game` out. If your story is in several files, name the one that includes the
others.

See [importing a project](/migration/importer-boundaries/) for previews and how files are written.

## Example

```text title="bakery.ink"
VAR coins = 5
VAR player_name = ""
EXTERNAL give_loaf(kind)
-> counter

=== counter ===
Fresh rye loaves, {player_name}. #speaker:nadia #id:rye_offer
* {coins >= 3} [Buy one #id:buy]
  ~ coins -= 3
  ~ give_loaf("rye")
  Mind your fingers. #speaker:nadia #id:mind
* [Leave #id:leave] -> street
- Close the door! #id:door
-> END

=== street ===
The bell rings behind you. #id:bell
-> END
```

Each Recite choice jumps to a block. The lines under a choice become one block, and the lines after
the choices become another:

```recite title="src/bakery.recite"
:: counter default
> speaker=nadia @rye_offer
  Fresh rye loaves, {player_name}.
  ? requires=(coins_at_least(3)) @buy
    Buy one
    -> counter_3
  ? @leave
    Leave
    -> street

:: counter_2
> @door
  Close the door!
-> END

:: counter_3
! blocking change_coins(-3)
! blocking give_loaf("rye")
> speaker=nadia @mind
  Mind your fingers.
-> counter_2

:: street
> @bell
  The bell rings behind you.
-> END
```

## Variables

In Recite, your game stores the variables. Check them with conditions and change them with effects:

| Ink               | Recite                        |
| ----------------- | ----------------------------- |
| `{coins >= 3: …}` | `:if coins_at_least(3)`       |
| `{met: …}`        | `:if met()`                   |
| `~ coins -= 3`    | `! blocking change_coins(-3)` |
| `~ met = true`    | `! blocking set_met(true)`    |

Ink also counts how often you visit each knot, stitch, choice and gather. If your story uses a
count, you get a variable for it:

| Ink                     | Recite                            |
| ----------------------- | --------------------------------- |
| `{market: …}`           | `:if visited_market()`            |
| `{market > 2: …}`       | `:if visits_market_over(2)`       |
| `* [Buy one]` in a loop | `requires=(not picked_buy_one())` |

With `--game`, you get [code for all of these](/migration/importer-boundaries/#game-code) and a
handler to fill in for each `EXTERNAL` function, such as `give_loaf`. See
[Remember visits and topics](/guides/visit-history/) for a runnable host and fixture.

## Hidden choices

Ink omits a choice when its condition fails or when a player returns after picking it once. Recite's
`requires=` shows the option text and prevents selection. When this can expose a choice, the import
preview warns at the Ink choice's source line. Pass `--accept-partial` to write the project with
those locks:

```sh
recite import bakery.ink --game unity --accept-partial --output bakery
```

To keep a choice hidden, use `:if` to select which prompt to show and include the choice only where
it is available. Keep each existing choice ID on one definition.

## How it maps

| Ink                               | Recite                                            |
| --------------------------------- | ------------------------------------------------- |
| Knot, stitch or label             | Block. `= deck` in `=== ship` becomes `ship.deck` |
| Lines before the first knot       | A block called `start`                            |
| `#speaker:` tag                   | Speaker                                           |
| `#id:` tag                        | Line or choice ID                                 |
| Other tags                        | Metadata                                          |
| `{condition: … \| …}`             | `:if`, or `requires=` on a choice                 |
| `{n == 1: One crate\|{n} crates}` | Plural line                                       |
| `~ function()`                    | `blocking` effect                                 |
| `{variable}`                      | Placeholder                                       |
| `CONST`                           | Its value                                         |
| Comments and `TODO:`              | Comment                                           |

If a line has conditions in its text, you get a line for each version, up to four. Only the first
keeps the ID.

## What to change by hand

Recite can't convert these. It imports the rest of the knot and leaves each one where it was, as a
`# TODO:` comment:

- sequences, cycles and shuffles, such as `{one|two}` and `{~heads|tails}`
- tunnels, threads and knots with parameters, such as `-> market(3)`
- lists and `temp` variables
- calculations, such as `{gold + 1}` or `~ gold = price * 2`, and comparisons between two variables
- `RANDOM()`, `TURNS_SINCE()` and Ink's other built-in functions
- choices with a condition in their text
- jumps and tags in `{…}` partway through a line
- choices inside `{…}`, unless more choices follow them

```text title="square.ink"
Back again? #id:again
{~It's raining.|It's sunny.} #id:weather
Mind the step. #id:step
```

```recite title="src/square.recite"
> @again
  Back again?
# TODO: {~It's raining.|It's sunny.} #id:weather
> @step
  Mind the step.
```

You can play the dialogue without those passages. `MIGRATION.md` in the new project lists each one,
with an example of how to write it in Recite. Follow it yourself or give it to an LLM. When you
finish, check for missing or changed lines:

```sh
recite import ../square.ink --check .
```

If a `{` has no `}`, or a knot has parameters, the whole knot is left as a comment.

These import with a warning:

- Ink joins lines with `<>`, and when a line ends in a jump such as `-> market`. Recite only joins
  them if the second line comes straight after the `<>`. Otherwise, you get two lines.
- If no choice is available, Ink stops. Recite waits for a choice, so add one without a condition.
- Functions that only change variables become those changes. Recite doesn't import the story's other
  functions. Write them in your game.
- Recite leaves out tags for the whole story and tags with variables.
- Lines at the top of an `INCLUDE` file don't play on their own in Recite. Jump to them where the
  file is included.
- If you use a function or tag in two different ways, such as `fade()` and `fade(2)`, you get no
  schema or game code. Use it the same way everywhere, then import again.
- Without `--game`, Recite leaves out the first value of a `VAR`, unless it's `0`, `false` or empty
  text. Set it in your game.
