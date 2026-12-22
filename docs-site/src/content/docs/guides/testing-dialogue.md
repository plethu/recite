---
title: Testing dialogue
description: Verify source, conditions, effects, coverage, and saves in CI without opening the game.
---

Recite lets you catch broken dialogue before anyone launches the engine. Start with a short
quest-giver scene: a town captain hires the player to clear a basilisk out of the old mill, warns
them if they lack a mirror shield, and starts the quest once they accept.

```recite title="src/bounty.recite"
:: bounty_desk default speaker=captain

> @bounty_intro
  The mill road's been shut since Tuesday. Something with scales moved into the wheelhouse.

:match quest_stage(mill_basilisk)
  :case open
    ? @bounty_accept
      I'll clear the wheelhouse.
      -> accept_job
    ? @bounty_later
      Ask me again after breakfast.
      -> END
  :case done
    > @bounty_done
      Road's open again, thanks to you.
    -> END
  :case _
    > @bounty_pending
      Still crawling with scales up there. Come back once the wheelhouse is clear.
    -> END

:: accept_job speaker=captain

:if has_item(mirror_shield)
  > @bounty_ready
    Good, you brought a polished shield. Don't look it in the eye.
:else
  > @bounty_warn
    Buy a mirror shield from Orla before you go, unless you fancy becoming a lawn ornament.

! blocking start_quest(mill_basilisk)
-> END
```

A runtime fixture supplies the choices, condition values, and blocking-effect acknowledgements for a
headless run:

```toml title="tests/bounty-equipped.toml"
[dialogue]
choices = ["bounty_accept"]

[conditions]
"quest_stage(mill_basilisk)" = { enum = "open" }
"has_item(mirror_shield)" = true

[effects]
auto_ack_blocking = true
```

`choices` lists choice IDs in play order. Because it uses IDs, rewording a line never breaks a
fixture. `recite run` and `recite trace` fail if a condition or choice is missing, if the next
choice isn't on offer, or if any are left over at the end. The error names the condition, or the
prompt and the choices it offers.

You don't have to write a fixture by hand. Play the scene, and Recite saves what you chose:

```sh
recite play --record tests/bounty-equipped.toml
```

If the fixture already exists, `--record` plays what it can and asks you for the rest. It's the
quickest way to update a fixture after the scene changes.

In Writer, preview a scene from its first beat. When the conversation ends, choose **Save run as
fixture**.

In a project, a fixture names its scene with the scene's `id` from `recite.project.toml`:

```toml
[dialogue]
scene = "bounty"
```

`recite run`, `recite trace`, `recite coverage` and `recite report` then start the fixture at that
scene's start block. A fixture that names no scene runs from every scene's start block, with a
warning when the project has more than one. `recite project upgrade` adds `scene` to each fixture
that runs in only one scene.

A single condition value holds for the whole run. Some conditions change along the way:

- one that an effect changes, such as `quest_stage(mill_basilisk)` after
  `start_quest(mill_basilisk)`
- one behind a once-only option, which is gone after the first visit

For these, give a list. The run uses the next value each time the condition is checked, so a hub
that checks `asked(mill)` on each of three visits needs three:

```toml
[dialogue]
choices = ["ask_mill", "ask_orla", "leave"]

[conditions]
"asked(mill)" = [false, true, true]
```

If the values run out, the run fails and names the condition.

Before 0.3.2, fixtures used a `[choices]` table keyed by line or block ID. It still works, with a
warning, until 0.4.0. `recite project upgrade` converts it.

## Validate, run, and trace

```sh
recite validate src --schema schema/game.schema.json
recite compile src --schema schema/game.schema.json -o build/dialogue.recitec
recite run build/dialogue.recitec --block bounty_desk --fixture tests/bounty-equipped.toml
recite trace build/dialogue.recitec --block bounty_desk --fixture tests/bounty-equipped.toml
recite project validate --fresh .
```

Without `--fresh`, `recite project validate` also checks the dialogue and the fixtures selected by
`[discovery].fixtures` (without running them). It fails if a fixture can't be read, names a scene
the project doesn't declare, or lists a choice that isn't in the dialogue or can't be reached from
its scene.

`recite run` prints the transcript, including every condition query and emitted effect:

```text
CAPTAIN    The mill road's been shut since Tuesday. Something with scales moved into the wheelhouse.  bounty_intro
condition  quest_stage(mill_basilisk)  enum open
choose
     >  1  I'll clear the wheelhouse.  bounty_accept
        2  Ask me again after breakfast.  bounty_later
condition  has_item(mirror_shield)  true
CAPTAIN    Good, you brought a polished shield. Don't look it in the eye.  bounty_ready
effect     start_quest(mill_basilisk)  blocking, acknowledged
end        end of the conversation
```

`recite trace` writes structured records for lines, choices, metadata, effect order, and
termination. Snapshot or assert on structured JSON (`--format json`) rather than terminal layout,
and add separate fixtures for branches that exercise materially different game states.

## Branch coverage

Configure your fixture globs once in `recite.project.toml`:

```toml title="recite.project.toml"
[discovery]
fixtures = ["tests/*.toml"]
```

Then run `recite coverage` to list every block, line, choice, and branch arm that no fixture
reached:

```sh
recite coverage build/dialogue.recitec
recite coverage build/dialogue.recitec --require coverage.toml
```

With only `tests/bounty-equipped.toml`, coverage shows which lines and arms still lack a fixture:

```text
build/dialogue.recitec from 1 fixture, starting at bounty_desk
  tests/bounty-equipped.toml: completed in 8 steps
blocks: 2 of 2 entered
lines: 2 of 5 delivered
choices: 1 of 2 selected, 1 more offered
branch arms: 2 of 5 taken; arms are named by source location and move when the source above them changes

not reached by these fixtures:
  choice @bounty_later at src/bounty.recite:11:5, offered but not selected
  arm src/bounty.recite:6:1#done at src/bounty.recite:14:3
  line @bounty_done at src/bounty.recite:15:5
  arm src/bounty.recite:6:1#_ at src/bounty.recite:18:3
  line @bounty_pending at src/bounty.recite:19:5
  arm src/bounty.recite:25:1#else at src/bounty.recite:25:1
  line @bounty_warn at src/bounty.recite:29:3
```

Add a second fixture for the unarmed branch and list the paths CI must keep covering in
`coverage.toml`:

```toml title="tests/bounty-unarmed.toml"
[dialogue]
choices = ["bounty_accept"]

[conditions]
"quest_stage(mill_basilisk)" = { enum = "open" }
"has_item(mirror_shield)" = false

[effects]
auto_ack_blocking = true
```

```toml title="coverage.toml"
blocks = ["bounty_desk", "accept_job"]
lines = ["bounty_ready", "bounty_warn"]
choices = ["bounty_accept"]
```

Running `recite coverage build/dialogue.recitec --require coverage.toml` now closes the `:else`
warning branch and exits 0:

```text
build/dialogue.recitec from 2 fixtures, starting at bounty_desk
  tests/bounty-equipped.toml: completed in 8 steps
  tests/bounty-unarmed.toml: completed in 8 steps
blocks: 2 of 2 entered
lines: 3 of 5 delivered
choices: 1 of 2 selected, 1 more offered
branch arms: 3 of 5 taken; arms are named by source location and move when the source above them changes

not reached by these fixtures:
  choice @bounty_later at src/bounty.recite:11:5, offered but not selected
  arm src/bounty.recite:6:1#done at src/bounty.recite:14:3
  line @bounty_done at src/bounty.recite:15:5
  arm src/bounty.recite:6:1#_ at src/bounty.recite:18:3
  line @bounty_pending at src/bounty.recite:19:5
```

Pass `--require` with a list of IDs or blocks that must be covered, so CI fails if a refactor leaves
a critical path uncovered.

### Writing the missing fixtures

`--generate-missing` writes the fixtures your project lacks. It works out what the game would have
to answer to reach each missing part and still get to END, and plays the scene to check:

```sh
recite coverage --generate-missing
```

```text
wrote tests/bounty_pending.toml to reach line @bounty_pending
wrote tests/bounty_done.toml to reach line @bounty_done
wrote tests/bounty_later.toml to reach choice @bounty_later
wrote tests/bounty_warn.toml to reach line @bounty_warn
```

It needs a project, puts the fixtures in the folder `[discovery].fixtures` selects from, and never
overwrites a file. If it finds no way through a part to END, it says so instead. Interpolated values
are placeholders, such as `1` or `text`, so replace any you care about.

### Dialogue nothing can reach

Some dialogue can't be reached whatever the game's state. `recite coverage` lists it separately and
says why. Here, someone checks for the shield again inside the `:else` for not having it:

```text
warning[RECITE_PROJECT013]: this branch never runs: `has_item(mirror_shield)` can't be true here
   --> src/bounty.recite:29:3
   |
29 |   :if has_item(mirror_shield)
   |   ^^^^^^^^^^^^^^^^^^^^^^^^^^^
   = related: an earlier check only leads here when `not has_item(mirror_shield)` is true (src/bounty.recite:25:1)
```

It also warns about a choice whose `requires=` contradicts itself, a block the scene can never end
from, and a loop that repeats without pausing for the game.

Coverage only warns about what it can prove. The game can only change its answers while the scene is
paused: at a line, a choice, or an immediate or blocking effect. Between those, a condition keeps
the answer it gave. A scene with too many paths to follow in full may get fewer warnings.

## Save compatibility

Test save/load both statically and in your engine adapter:

- Run `recite save impact --since <last-release> --check .` in CI to verify every save point in the
  edited dialogue either resumes deterministically or is explicitly allowed to fall back. See
  [Patching a shipped game](/guides/patching-saves/).
- In your engine tests, save at a choice prompt and at a blocking effect, restore against the
  compiled asset, and verify that the pending prompt or blocking effect ID is re-emitted cleanly.

## Wiring CI for your project

A typical game CI job runs the full check against a pinned `recite` CLI version:

```sh
recite validate src --schema schema/game.schema.json
recite id check src --since v1.0.0
recite compile src --schema schema/game.schema.json -o build/dialogue.recitec
recite project validate --fresh .
recite catalog status --check
recite coverage build/dialogue.recitec --require coverage.toml
recite save impact --since v1.0.0 --check .
```

Add `--format structured` on any command whose diagnostics your CI parses as JSON. See
[Working as a team](/guides/team-workflow/) for multi-branch merge checks and schema drift gates.
