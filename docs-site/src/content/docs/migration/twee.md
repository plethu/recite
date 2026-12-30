---
title: Twine imports
description: What Twine stories become in Recite, and what to change by hand.
---

```sh
recite import bakery.twee --game unity --output bakery
```

`--game` writes [the code for your game](#variables). Use `godot` or `typescript` instead of
`unity`, or leave `--game` out. If your story is in several files, name their folder.

If the folder contains separate stories or translations, name the files for one story instead. For
example, run `recite import bakery.fr.twee` to preview the French version. A story can have one
`StoryData` passage across all its files. If it specifies a `start`, that name must match exactly
one dialogue passage. Omit `start` to use the first `Start` passage when one exists.

Recite reads SugarCube and Harlowe stories in Twee. To get a Twee file from Twine, open your story
and choose **Build → Export As Twee**. For stories in other formats, Recite only imports the text
and links.

See [importing a project](/migration/importer-boundaries/) for previews and how files are written.

## Example

```text title="bakery.twee"
:: Counter
Nadia: Fresh rye loaves, $player_name.
<<if $coins gte 3>>[[Buy one|Buy]]<</if>>
[[Leave|Street]]

:: Buy
<<set $coins -= 3>>
<<give_loaf "rye">>
Nadia: Mind your fingers.
[[Leave|Street]]

:: Street
The bell rings behind you.
```

Each passage becomes a block, and each link becomes a choice:

```recite title="src/bakery.recite"
:: Counter default
> speaker=Nadia @s4zxyb1
  Fresh rye loaves, {player_name}.
  ? requires=(coins_at_least(3)) @sk3xyfm
    Buy one
    -> Buy
  ? @q03t31h
    Leave
    -> Street

:: Buy
! blocking change_coins(-3)
! blocking give_loaf("rye")
> speaker=Nadia @cz04tm2
  Mind your fingers.
  ? @wfmd17n
    Leave
    -> Street

:: Street
> @tvzqk7s
  The bell rings behind you.
-> END
```

## Variables

In Recite, your game stores the variables. Check them with conditions and change them with effects:

| SugarCube              | Harlowe                   | Recite                        |
| ---------------------- | ------------------------- | ----------------------------- |
| `<<if $coins gte 3>>`  | `(if: $coins >= 3)`       | `:if coins_at_least(3)`       |
| `<<if $met>>`          | `(if: $met)`              | `:if met()`                   |
| `<<set $coins -= 3>>`  | `(set: $coins to it - 3)` | `! blocking change_coins(-3)` |
| `<<set $met to true>>` | `(set: $met to true)`     | `! blocking set_met(true)`    |

Twine also tracks which passages you visit. If your story checks this, you get a variable for it:

| SugarCube                  | Harlowe                              | Recite                      |
| -------------------------- | ------------------------------------ | --------------------------- |
| `<<if visited("Market")>>` | `(if: (history:) contains "Market")` | `:if visited_market()`      |
| `<<if visited() gt 1>>`    | `(if: visits > 1)`                   | `:if visits_market_over(1)` |

With `--game`, you get [code for all of these](/migration/importer-boundaries/#game-code) and a
handler to fill in for each of your own macros, such as `<<give_loaf>>`.

## How it maps

| Twine                                        | Recite                            |
| -------------------------------------------- | --------------------------------- |
| Passage                                      | Block                             |
| The start passage                            | Where the dialogue starts         |
| `Nadia:` at the start of a line              | Speaker                           |
| Link                                         | Choice                            |
| `<<if>>`, `<<switch>>`, `(if:)`, `(unless:)` | `:if`, or `requires=` on a choice |
| `<<goto>>`, `(go-to:)`                       | Jump                              |
| `$variable`, `<<print>>`, `(print:)`         | Placeholder                       |
| Your own macros                              | `blocking` effect                 |
| Bold, italics and other styles               | Markup, such as `[b]`             |
| Passage tags                                 | Metadata                          |
| Comments                                     | Comment                           |

If a line has conditions in its text, you get a line for each version, up to four.

A link in the middle of a sentence stays in the line as text and also becomes a choice: `You could
[[go home|Home]].` becomes the line "You could go home." and the choice "go home".

## What to change by hand

Recite can't convert these. It imports the rest of the passage and leaves each one where it was, as
a `# TODO:` comment:

- calculations, such as `<<= $coins + 1>>`, and comparisons between two variables
- `either()`, `random()` and other random picks
- arrays, objects, datamaps and `_temporary` variables
- loops, and passages inside other passages, such as `<<include "Market">>`
- links that show or replace text on the same page, such as `<<linkreplace>>` and `(link-reveal:)`
- links that go to a passage named in a variable, or back to the last passage
- links with a condition in their text
- text boxes, checkboxes and dropdowns
- sound, pictures and timed text

```text title="square.twee"
:: Square
Back again?
<<audio "rain" play>>
Mind the step.
```

```recite title="src/square.recite"
:: Square default
> @c96d850
  Back again?
# TODO: <<audio "rain" play>>
> @y9rg444
  Mind the step.
-> END
```

You can play the dialogue without those parts. `MIGRATION.md` in the new project lists each one,
with an example of how to write it in Recite. Follow it yourself or give it to an LLM. When you
finish, check for missing or changed lines:

```sh
recite import ../square.twee --check .
```

If an `<<if>>` has no `<</if>>`, Recite leaves the whole passage as a comment.

These import with a warning:

- Recite leaves out scripts, stylesheets, and passages that Twine shows around other passages, such
  as `StoryCaption` or those with a `header` tag.
- Recite leaves out colours, fonts and transitions.
- If no link is available, a Twine passage stops. Recite waits for a choice, so add one without a
  condition.
- Without `--game`, Recite leaves out the values that `StoryInit` or a `startup` passage sets,
  unless they're `0`, `false` or empty text. Set them in your game.
