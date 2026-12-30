---
title: Source Format
description: Author-facing reference for Recite source syntax.
---

Recite source is a line-oriented format for named dialogue blocks, localisable lines, choices,
conditions, and effect requests. Headers carry structured data. Indented body text carries dialogue
prose.

## Minimal scene

```recite
:: boarding_check default speaker=agent

> mood=tired @boarding_halt
  Shuttle boards in two minutes. Have you got a transit pass?

:if has_boarding_pass(player)
  ? @show_pass
    Cleared by flight ops this morning.
    -> airlock_open

? @turn_back
  I'll catch the next orbital launch.
  -> END

:: airlock_open speaker=agent

! blocking unlock_airlock(bay_four)

> @boarding_cleared
  Pass checks out. Head down the gantry and strap in before the chime.

-> END
```

## Statements

Statement headers carry fields and metadata; indented lines below hold prose or nested statements.
Blank lines inside a prose body are preserved as paragraph breaks.

| Sigil              | Construct     | Example                                   | Notes                                                               |
| ------------------ | ------------- | ----------------------------------------- | ------------------------------------------------------------------- |
| `::`               | Block         | `:: boarding_check default speaker=agent` | Named entry point; `default` marks the default starting block.      |
| `>`                | Line          | `> speaker=agent @boarding_halt`          | Indented prose body; header ends with a stable `@id`.               |
| `?`                | Choice        | `? tone=polite @show_pass`                | Indented choice text and `->` target; header ends with `@id`.       |
| `!`                | Effect        | `! blocking unlock_airlock(bay_four)`     | Typed request (`immediate`, `deferred`, or `blocking`).             |
| `->`               | Target        | `-> airlock_open` / `-> END`              | Jumps to another block or ends traversal.                           |
| `:if` / `:else`    | Branch        | `:if has_boarding_pass(player)`           | Structural conditional over host-supplied boolean conditions.       |
| `:match` / `:case` | Enum dispatch | `:match lift_status(shaft_b)`             | Exhaustive branch over a schema-declared enum (`:case _` wildcard). |
| `#`                | Comment       | `# comment`                               | Ignored by the compiler.                                            |

## Lines and speakers

Dialogue prose is not a quoted string. It is the indented body owned by a line header:

```recite
> speaker=cole portrait=weary @case_note
  The safe was unlocked from the inside.
```

Speaker is structured data on the header, not text parsed from the body. Write `speaker=cole`
instead of `Cole: The safe was unlocked from the inside.` so validation, localisation, runtime
output, and adapters all see the same speaker value.

When a project schema declares speakers, `recite validate --schema` catches typos before the build
reaches the game. Writing `speaker=col` when the schema declares `cole` fails with a suggestion:

```text
error[RECITE_VALIDATE051]: unknown speaker `col`
  --> scene.recite:2:11
  |
2 | > speaker=col @case_note
  |           ^^^
  = help: did you mean `cole`?
```

## Block default speaker

A block can provide a default speaker for lines that do not name one:

```recite
:: heist_comms default speaker=handler

> @vault_plan
  Guard changes shift at midnight. You have four minutes to clear the gallery.

> speaker=maya @alarm_note
  Three minutes. The east corridor still has pressure plates.

> mood=dry @comms_reply
  Three minutes, then. Watch where you step.
```

Here `@vault_plan` and `@comms_reply` inherit `handler`, while `@alarm_note` overrides it with
`maya`. Only `speaker` inherits from the block header; other metadata stays on the statement that
declares it.

## Metadata

Metadata entries are ordered and checked against the project schema. Repeated keys are allowed when
the schema permits them.

```recite
:: workshop default speaker=orla location=clock_bench

> portrait=focused caption="Mainspring clicks into place" @bench_greet
  Leave the pocket watch by the oil lamp. I'll look at the escapement after lunch.
```

Bare values are symbols or references (`portrait=focused`, `location=clock_bench`). Quoted values
are literal strings (`caption="Mainspring clicks into place"`). Block metadata describes the block
itself; attach presentation cues, tags, or translator context directly to the line or choice they
belong to.

## Names

The names you choose start with a letter or `_`, then have letters, digits, `_`, `.` or `-`, in any
script: `開始`, `Élodie`, `hub.market`.

A block, speaker, metadata key or enum value with any other name, such as `l'été` or `1st`, still
works and gets a warning. Recite 0.4.0 won't accept it.

## Placeholders and plural lines

A placeholder shows a value the game supplies when the line plays. Write the input's name in braces:

```recite
> speaker=rhea @greet_player
  Welcome back, {player_name}.
```

A plural line has two forms: the body line for a count of one, and a `|` line for any other count.
`plural=` names the whole-number input used to choose between them. Catalogues hold each language's
plural forms, selected using the same input.

```recite
> speaker=rhea plural=letters_remaining @letters_left
  You have one letter left.
  | You have {letters_remaining} letters left.
```

The project schema declares the inputs scenes can use and each input's type:

```toml
[inputs.player_name]
type = "string"

[inputs.letters_remaining]
type = "int"
```

An input's name starts with a letter and can have letters, digits and `_`, in any script but without
capitals. Types are `string`, `int`, `float` and `bool`. With a schema, a placeholder must name a
declared input, and a plural line's input must be an `int`:

```text
error[RECITE_VALIDATE045]: `plyer_name` is not an input the schema declares
  --> scene.recite:4:3
  |
4 |   Welcome back, {plyer_name}.
  |   ^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

Without a schema, placeholders aren't checked against declarations. They show whatever value the
game supplies, and a plural line's input must be a whole number when the line plays.

Write `\{` and `\}` for literal braces.

On choices and single-form lines, `plural` is ordinary metadata. The game also receives it as
metadata when a two-form line uses `bind=(count:int=$value)` to choose the form.
[`recite project upgrade`](/reference/cli/#upgrading-recite) keeps the binding on that line so the
metadata survives.

## Markup

Tags in square brackets mark part of a line, such as its style or timing:

```recite
> @back_already
  [slow]Back already?[/slow] [pause]Sit down.
```

Your game receives the tags in the line's text and decides what each one does. Declare every tag in
the schema. `requires_closing` says whether it needs a closing tag:

```toml
[markup.slow]
requires_closing = true
translatable = true

[markup.pause]
requires_closing = false
translatable = false
```

Recite then reports misspelled and unclosed tags. `recite catalog status` and the other catalogue
commands refuse a translation that is missing a tag. Editors with Recite's language server suggest
your tags when you type `[`.

Tag names can use any script, such as `[強調]`. An accented or non-Latin name is a tag only when the
schema declares it. Otherwise it's plain text, so a note such as `[注]` needs no change.

Prefix a bracket with a backslash to keep it out of markup, as in `\[sic\]`. Your game receives both
the brackets and their backslashes.

## Choices and targets

Choices are localisable records with stable IDs, body text, metadata, and a target:

```recite
? tone=polite @hire_accept
  Tell me who paid for the cargo manifest.
  -> follow_lead

? @hire_decline
  Not for forty silver.
  -> END
```

Targets jump to another block or end traversal with `END`. Unknown targets fail validation.

Choose between `requires=(...)` and `:if` depending on whether locked options should stay visible:

| Mechanism        | Included in prompt?     | Player-facing reason              | Typical use                                                 |
| ---------------- | ----------------------- | --------------------------------- | ----------------------------------------------------------- |
| `requires=(...)` | Yes, marked unavailable | Optional `reason=...` from schema | Show a locked option (e.g. missing key or stat check).      |
| `:if ...`        | No, omitted when false  | None                              | Hide options that make no sense in the current world state. |

Choices may be nested under a line to form a prompt:

```recite
> @drawer_prompt
  The desk drawer is locked, though the keyhole is clean.

  ? requires=(has_item(desk_key)) @drawer_unlock
    Try the small key from the coat pocket.
    -> open_drawer

  ? @drawer_leave
    Leave the desk alone.
    -> END
```

## Conditions and effects

Conditions are pure queries evaluated by the host. They control which branches run without mutating
game state:

```recite
:if spared_smuggler()
  > speaker=tessa @camp_spared
    You let Korin keep his boat. Let's hope he's worth it.
:else
  > speaker=tessa @camp_arrested
    Korin's in the lockup, and the coast is quieter for it.
```

In `:if` and `requires=(...)`, write `not` or `!` for negation, `and` or `&&` for conjunction, and
`or` or `||` for disjunction. Negation binds first, then conjunction, then disjunction. Parentheses
override that order. Recite evaluates from left to right and skips operands once the result is
known.

```recite
:if !asked("mill") && (knows() or curious())
  -> ask_about_mill
```

You can mix spellings and omit spaces around the symbolic operators. Formatting keeps the spelling
you wrote.

Use `:match` and `:case` for schema-declared enum values:

```recite
:match lift_status(shaft_b)
  :case ready
    -> board_lift
  :case locked
    > speaker=dispatcher @lift_locked
      Service lift's locked out from the control room. Take the stairs.
  :case _
    -> END
```

Effects are typed requests emitted to the host; your game code handles the actual mutation, audio,
animation, or inventory change.

```recite
! immediate play_sfx(airlock_hiss)
! deferred complete_contract(cargo_run)
! blocking unlock_airlock(bay_four)
```

| Timing      | When emitted                       | Traversal behaviour                                                            |
| ----------- | ---------------------------------- | ------------------------------------------------------------------------------ |
| `immediate` | As traversal reaches the statement | Emitted in order; traversal keeps going without waiting.                       |
| `deferred`  | Collected and returned on `END`    | Queued during the scene and delivered together when the conversation finishes. |
| `blocking`  | As traversal reaches the statement | Pauses traversal until your game acknowledges the request by its stable ID.    |

### Naming arguments

You can name arguments, in any order. Unnamed arguments come first, in schema order:

```recite
! blocking transfer(from=bay_two, to=bay_four)

? requires=(has_item(player, item=brass_key)) @unlock
  Try the brass key.
  -> open_door
```

Name arguments when two have the same type. Otherwise, reordering the schema swaps them and the
dialogue still compiles. Recite warns about these calls, and
[`recite project upgrade`](/reference/cli/#upgrading-recite) adds the names.

Named arguments need a [schema](/adapters/authoring/).

## Stable IDs

Every line and choice needs a stable ID before compilation:

```recite
> @dispatch_check
  Tower Four, read me? Visibility on the north ridge just dropped to twenty metres.

? @dispatch_ask_storm
  Any word on how fast the front is moving?
  -> storm_report
```

A line or choice header ends with one `@id` field after its metadata. IDs start with a lowercase
letter or `_` and may contain lowercase letters, digits, `_`, `.`, and `-`. Write a readable ID
yourself, or leave it blank and let `recite id assign` or your editor's quick fix append a generated
seven-character ID.

Once written, an ID is frozen—localisation, fixtures, traces, and player saves all key on it, so
normal tooling never rewrites existing IDs. Editing prose keeps the ID intact (refresh PO catalogues
afterwards so translators review the changed wording). When you genuinely need to rename an ID, use
`recite id rename`, `recite id reassign`, or your editor's rename action so the header and matching
PO `msgctxt` entries stay in sync.

## Glossary

Recite Writer uses narrative terms for writers, while the source format and CLI name constructs
after their syntax:

| Writer               | Source format and CLI | Notes                                                                   |
| -------------------- | --------------------- | ----------------------------------------------------------------------- |
| scene                | `.recite` file        | One file of blocks. Writer's sidebar lists scenes.                      |
| beat                 | block (`:: name`)     | One named block; a map card in Writer.                                  |
| line                 | line (`> … @id`)      | A localisable line of dialogue with an optional speaker.                |
| reply                | choice (`? … @id`)    | An option the player picks; its `->` target is the reply's destination. |
| Try scene, Run scene | `recite play`         | Both traverse the compiled scene with the same runtime.                 |
| problems             | diagnostics           | Writer's status bar counts the open scene's diagnostics.                |

## Related docs

- [CLI reference](/reference/cli/)
- [Migration overview](/migration/)
