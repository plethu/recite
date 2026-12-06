---
title: Source Format
description: Author-facing reference for Recite source syntax.
---

Recite source is a line-oriented format for named dialogue blocks, localisable lines, choices,
conditions, and effect requests. Headers carry structured data. Indented body text carries dialogue
prose.

## Minimal scene

```recite
:: gate_check default speaker=guard

> mood=impatient @b1w0tg8
  Papers?

:if has_pass(player)
  ? @w388zqy
    Here they are.
    -> open_gate

:: open_gate speaker=guard

! blocking set_gate_open(town_gate)

> @xg4jb1d
  Go on.

-> END
```

## Statements

Statement headers carry fields and metadata; indented lines below hold prose or nested statements.
Blank lines inside a prose body are preserved as paragraph breaks.

| Sigil              | Construct     | Example                               | Notes                                                               |
| ------------------ | ------------- | ------------------------------------- | ------------------------------------------------------------------- |
| `::`               | Block         | `:: gate_check default speaker=guard` | Named entry point; `default` marks the default starting block.      |
| `>`                | Line          | `> speaker=guard @a6p6x73`            | Indented prose body; header ends with a stable `@id`.               |
| `?`                | Choice        | `? tone=polite @m8tz49s`              | Indented choice text and `->` target; header ends with `@id`.       |
| `!`                | Effect        | `! blocking set_gate_open(town_gate)` | Typed request (`immediate`, `deferred`, or `blocking`).             |
| `->`               | Target        | `-> open_gate` / `-> END`             | Jumps to another block or ends traversal.                           |
| `:if` / `:else`    | Branch        | `:if has_pass(player)`                | Structural conditional over host-supplied boolean conditions.       |
| `:match` / `:case` | Enum dispatch | `:match gate_state(town_gate)`        | Exhaustive branch over a schema-declared enum (`:case _` wildcard). |
| `#`                | Comment       | `# comment`                           | Ignored by the compiler.                                            |

## Lines and speakers

Dialogue prose is not a quoted string. It is the indented body owned by a line header:

```recite
> speaker=guard portrait=neutral @qekwjc5
  Move along.
```

Speaker is structured data on the header, not text parsed from the body. Write `speaker=guard`
instead of `Guard: Move along.` so validation, localisation, runtime output, and adapters all see
the same speaker value.

## Block default speaker

A block can provide a default speaker for lines that do not name one:

```recite
:: gate_check default speaker=guard

> @gate_001
  Papers?

> speaker=captain @gate_002
  Let them through.

> mood=impatient @gate_003
  Well?
```

Here `@gate_001` and `@gate_003` inherit `guard`, while `@gate_002` overrides it with `captain`.
Only `speaker` inherits from the block header; other metadata stays on the statement that declares
it.

## Metadata

Metadata entries are ordered and checked against the project schema. Repeated keys are allowed when
the schema permits them.

```recite
:: gate_check default speaker=guard location=town_gate

> portrait=neutral caption="Door closes" @gate_004
  Last warning.
```

Bare values are symbols or references (`portrait=neutral`, `location=town_gate`). Quoted values are
literal strings (`caption="Door closes"`). Block metadata describes the block itself; attach
presentation cues, tags, or translator context directly to the line or choice they belong to.

## Choices and targets

Choices are localisable records with stable IDs, body text, metadata, and a target:

```recite
? tone=polite @njnwr3m
  Here they are.
  -> open_gate

? @gate_leave
  I'll come back later.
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
> @gate_prompt_001
  What do you show the guard?

  :if has_pass(player)
    ? @hewxgyh
      The signed pass.
      -> open_gate

  ? @gate_back_away
    Nothing.
    -> END
```

## Conditions and effects

Conditions are pure queries evaluated by the host. They control which branches run without mutating
game state:

```recite
:if reputation_at_least(town_guard, 3)
  > @gate_known_001
    I know you. Go on.
:else
  > @gate_unknown_001
    Papers?
```

Use `:match` and `:case` for schema-declared enum values:

```recite
:match gate_state(town_gate)
  :case open
    -> open_gate
  :case closed
    > @gate_closed_001
      Not today.
  :case _
    -> END
```

Effects are typed requests emitted to the host; your game code handles the actual mutation, audio,
animation, or inventory change.

```recite
! immediate play_sfx(gate_unlock)
! deferred mark_thread(gate_check, completed)
! blocking set_gate_open(town_gate)
```

| Timing      | When emitted                       | Traversal behaviour                                                            |
| ----------- | ---------------------------------- | ------------------------------------------------------------------------------ |
| `immediate` | As traversal reaches the statement | Emitted in order; traversal keeps going without waiting.                       |
| `deferred`  | Collected and returned on `END`    | Queued during the scene and delivered together when the conversation finishes. |
| `blocking`  | As traversal reaches the statement | Pauses traversal until your game acknowledges the request by its stable ID.    |

## Stable IDs

Every line and choice needs a stable ID before compilation:

```recite
> @gate_005
  Keep moving.

? @gate_ask_news
  Any news from the road?
  -> road_news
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
