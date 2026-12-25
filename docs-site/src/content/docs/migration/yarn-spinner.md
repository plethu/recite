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
! immediate take_coins(3)
> speaker=Nadia @mind
  Mind your fingers.
-> Counter_2

:: Street
> @bell
  The bell rings behind you.
-> END
```

## How it maps

| Yarn Spinner               | Recite                                                                    |
| -------------------------- | ------------------------------------------------------------------------- |
| Node                       | Block. The dialogue starts at the first file's `Start`, or its first node |
| `Name:` before a line      | Speaker, matched to a `display_name` in your schema                       |
| `#line:` tag               | Line or choice ID                                                         |
| Other hashtags and headers | Metadata                                                                  |
| `<<if>>` with a function   | `:if`, or `requires=` on a choice                                         |
| `<<if tide() == "low">>`   | `:match`                                                                  |
| `<<command>>`              | Effect                                                                    |
| `{$variable}`              | Placeholder, with its type from `<<declare>>`                             |
| `[plural]`                 | Plural line                                                               |
| `//` comment               | Comment                                                                   |

## What to change by hand

A node with any of these isn't imported, and the report lists each line to change. If another node
jumps to it, you get an empty block to fill in.

- `<<set>>`, and conditions that use a variable. In Recite, your game stores variables. Read one
  with a function and change it with a command.
- `visited()`, `dice()` and Yarn Spinner's other built-in functions
- `<<once>>`, `<<detour>>`, `<<return>>`, `<<enum>>`, `when:` and `=>` line groups
- calculations, such as `{$gold + 1}`
- `[select]` and `[ordinal]`

These import with a warning:

- A speaker's name with spaces, such as `Captain Hale`, becomes `Captain_Hale`.
- A variable's name changes if it has capitals: `$playerName` becomes `player_name`.
- The value in a `<<declare>>` is left out, unless it's `0`, `false` or empty text. Set it in your
  game.
- The `zero`, `two`, `few` and `many` texts in a `[plural]` are left out. A Recite source line has
  one text for 1 and one for every other count.
- If every option in a group has a condition and none is met, Yarn Spinner goes on to the next line.
  Recite waits for a choice, so add an option without a condition.

Node positions and colours are left out without a warning. Translations aren't imported.
