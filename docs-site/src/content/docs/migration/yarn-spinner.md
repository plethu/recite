---
title: Yarn Spinner imports
description: What Yarn Spinner scripts become in Recite, and what to change by hand.
---

```sh
recite import bakery.yarn --game unity --output bakery
```

`--game` writes [the code your game needs](#variables). Use `godot` or `typescript` instead of
`unity`, or leave it out. For a whole project, name its folder or `.yarnproject` file.

See [importing a project](/migration/importer-boundaries/) for previews and how files are written.

## Example

```text title="bakery.yarn"
title: Counter
---
<<declare $coins = 5>>
Nadia: Fresh rye loaves, {$player_name}. #line:rye_offer
-> Buy one <<if $coins >= 3>> #line:buy
    <<set $coins -= 3>>
    <<give_loaf rye>>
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
  ? requires=(coins_at_least(3)) @buy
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
! blocking change_coins(-3)
! blocking give_loaf("rye")
> speaker=Nadia @mind
  Mind your fingers.
-> Counter_2

:: Street
> @bell
  The bell rings behind you.
-> END
```

## Variables

In Recite, your game stores the variables. Check them with conditions and change them with effects:

| Yarn Spinner           | Recite                        |
| ---------------------- | ----------------------------- |
| `<<if $coins >= 3>>`   | `:if coins_at_least(3)`       |
| `<<if $met>>`          | `:if met()`                   |
| `<<set $coins -= 3>>`  | `! blocking change_coins(-3)` |
| `<<set $met to true>>` | `! blocking set_met(true)`    |

With `--game`, you get [code for all of these](/migration/importer-boundaries/#game-code) and a
handler to fill in for each of your own functions and commands, such as `<<give_loaf>>`.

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

Recite can't convert these. The rest of the node is imported, and each one is left where it was as a
`# TODO:` comment:

- `visited()`, `dice()` and Yarn Spinner's other built-in functions
- `<<once>>`, `<<detour>>`, `<<return>>`, `<<enum>>`, `when:` and `=>` line groups
- calculations, such as `{$gold + 1}` or `<<set $gold = $price * 2>>`, and comparisons between two
  variables
- `[select]` and `[ordinal]`, and a `[plural]` whose count can be a fraction

```text title="square.yarn"
Nadia: Back again? #line:again
<<if visited("Market")>>
    Nadia: How was the market? #line:market
<<endif>>
Nadia: Mind the step. #line:step
```

```recite title="src/square.recite"
> speaker=Nadia @again
  Back again?
# TODO: <<if visited("Market")>>
#           Nadia: How was the market? #line:market
#       <<endif>>
> speaker=Nadia @step
  Mind the step.
```

You can already play the dialogue, without those passages. `MIGRATION.md` in the new project lists
each one, with an example of how to write it in Recite. Follow it yourself or give it to an LLM.
When you finish, check that no line is missing or has changed:

```sh
recite import ../square.yarn --check .
```

If an `<<if>>` has no `<<endif>>`, or a command has no `>>`, the whole node is left as a comment.
Fix the script and import it again.

The lines of a node with a `when:` condition go in a new block. They don't play until you add a jump
to it.

These import with a warning:

- If you use a function, command or tag in two different ways, such as `<<fade>>` and `<<fade
  0.5>>`, you get no schema or game code. Use it the same way everywhere, then import again.
- Without `--game`, the value in a `<<declare>>` is left out, unless it's `0`, `false` or empty
  text. Set it in your game. A calculation, such as `<<declare $rich = $coins > 9>>`, is always left
  out.
- Without `--game`, you're told about each variable whose name changes. `$playerName` becomes
  `player_name`.
- The `zero`, `two`, `few` and `many` texts in a `[plural]` are left out. A Recite source line has
  one text for 1 and one for every other count.
- If every option in a group has a condition and none is met, Yarn Spinner goes on to the next line.
  Recite waits for a choice, so add an option without a condition.

Node positions and colours are left out without a warning.

## Translations

Name your `.yarnproject` file or its folder to import the translations too:

```sh
recite import Bakery.yarnproject --output bakery
```

Each string table under `localisation` in the project file becomes a
[catalogue](/guides/localisation/) in `locales/`. Recite matches translations to lines by their
`#line:` tags. A translated speaker name becomes that speaker's translated `display_name`.

If a line changed after it was translated, Recite marks the translation `fuzzy` and your game shows
the original text. Check the translation in the catalogue, then remove the mark.

Recite warns you about each translation that doesn't match its line, such as one missing the line's
`{0}`. Correct it in the string table, then import again.

Recite doesn't import translations from Unity's own Localization package.
