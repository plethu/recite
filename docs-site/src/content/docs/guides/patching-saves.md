---
title: Patching a shipped game
description: What happens to a player's save when a patch changes the dialogue, and how to check it before you ship.
---

Players save in the middle of conversations. When a patch changes the dialogue, Recite resumes each
save where the player left off if it can find that point again. If it can't, it hands your game a
fallback instead of an error. You can see which saves fall back before you ship the patch.

Saves taken between conversations are not affected: they hold no Recite session.

## What a save holds

A Recite save records where the conversation is. It uses the block's ID, the last line or prompt
before that point, and the statements after it, all through their stable `@` IDs. It also keeps the
effects the conversation has already requested, exactly as they were requested. It never holds game
state.

<figure class="doc-diagram">
  <figcaption>Save restore outcomes</figcaption>
  <div class="doc-split">
    <div class="doc-node doc-node-stamp">
      <strong>Resume check</strong>
      <span>snapshot bytes + patched .recitec matched by block &amp; stable @ IDs</span>
    </div>
    <svg class="doc-fork" viewBox="0 0 32 100" preserveAspectRatio="none" aria-hidden="true">
      <path d="M 0 50 L 14 50 L 14 24 L 30 24" class="f-teal" />
      <path d="M 0 50 L 14 50 L 14 76 L 30 76" class="f-plum" />
    </svg>
    <div class="doc-outcomes">
      <div class="doc-node doc-node-plate">
        <strong>Resumed (session continues)</strong>
        <span class="d-accent">exact · unchanged_block · text_edited · relocated</span>
      </div>
      <div class="doc-node doc-node-box">
        <strong>Fallback (no session started)</strong>
        <span class="d-plum">block_id · reason · pending &amp; deferred effects</span>
      </div>
    </div>
  </div>
</figure>

When you restore a save against a compiled asset, Recite compares the asset with the one the save
was taken against:

| Result            | When                                                                                                                                                                                  | What the player sees                                        |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| `exact`           | The asset is the one the save was taken against                                                                                                                                       | The conversation continues                                  |
| `unchanged_block` | The patch changed other blocks or files, the compiler, or the schema, but not the saved block                                                                                         | The conversation continues                                  |
| `text_edited`     | Only text, speakers, interpolation, or metadata changed in the saved block                                                                                                            | The conversation continues with the corrected text          |
| `relocated`       | The saved block's structure changed, but the saved point was found again through its stable IDs                                                                                       | The conversation continues, including any newly added lines |
| fallback          | The block is gone, the line or prompt that located the save is gone or moved to another block or branch, or a statement between that line and the save was added, removed, or changed | No session; your game handles the fallback                  |

A prompt that was waiting when the player saved is presented again on restore, so your code does not
need to store it separately. If the patch only changed text in that block, the prompt keeps the
availability it had when the player saved. For any structural change to the block—such as an added
choice or a new requirement on one—the runtime re-evaluates the prompt against your current
condition handlers.

A save taken after a conversation ended restores no conversation, whatever the patch changed.
Adapters report that no session is active, exactly as for the unpatched build.

A blocking effect that was waiting is emitted again with its original request ID, even when the
patch moved it. Acknowledge that same ID. Deferred effects collected before the save are delivered
as they were saved, even if the patch removed the effect from the source.

## Edits and their effect on saves

| Edit                                                                                                                       | Saves in the edited block               | Saves elsewhere                                                                                                    |
| -------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| Fix a typo or reword a line or choice                                                                                      | Resume, with the new text               | Unaffected                                                                                                         |
| Add a line before the last line the player saw, or after the save point                                                    | Resume; added lines after it are played | Unaffected                                                                                                         |
| Add a line between the last line the player saw and the save point, including before an `if` or `match` the save is inside | Fall back                               | Unaffected                                                                                                         |
| Add, remove, reorder, or re-gate choices at a waiting prompt                                                               | Resume; the prompt is evaluated again   | Unaffected                                                                                                         |
| Change an effect's arguments or a condition next to the save                                                               | Fall back                               | Unaffected                                                                                                         |
| Delete the line the player saved after, or move it to another block or branch                                              | Fall back                               | Unaffected                                                                                                         |
| Move that line within its block or branch                                                                                  | Resume after its new position           | Unaffected                                                                                                         |
| Rename or delete a block                                                                                                   | Fall back                               | Saves in blocks that divert or choose into it resume as `relocated`, and a prompt waiting there is evaluated again |
| Change a stable `@` ID                                                                                                     | Fall back at points that ID located     | Unaffected                                                                                                         |
| Update the compiler or the schema                                                                                          | Resume, usually as `unchanged_block`    | Unaffected                                                                                                         |

Recite never guesses. When two prompts could be the one the player saved at, the save falls back
with `landmark_ambiguous`.

## Check a patch before you ship it

Start from a shipped pit-wall radio scene:

```recite title="src/pit_wall.recite (shipped)"
:: pit_wall default speaker=engineer

> @box_call
  Box this lap. Left rear is loosing grip.

? @confirm_box
  Copy, coming in.
  -> pit_entry

? @stay_out
  One more lap.
  -> END

:: pit_entry speaker=engineer

> @entry_call
  Watch the damp line at the bollard.

! blocking open_telemetry(car_4)

> @entry_clear
  Crew is ready on softs.

-> END

:: post_race speaker=chief

> @debrief
  Good stint. Grab some water before the stewards call.

-> END
```

In a patch, you fix the `loosing` typo in `@box_call` to `losing`, leave `post_race` untouched, and
insert a speed-limiter reminder in `pit_entry` right before the blocking telemetry call:

```recite title="src/pit_wall.recite (patched pit_entry)"
:: pit_entry speaker=engineer

> @entry_call
  Watch the damp line at the bollard.

> @entry_limiter
  Hit the pit limiter at the white board.

! blocking open_telemetry(car_4)

> @entry_clear
  Crew is ready on softs.

-> END
```

`recite save impact` saves at every point a player could and restores each save against your patched
build. Compare the project with your last release tag:

```sh
recite save impact --since v1.2.0 .
```

```text
build/dialogue.recitec: 9 save points: 0 exact, 2 in unchanged blocks, 3 with edited text, 3 relocated, 1 falls back
src/pit_wall.recite:19:1: a save waiting for blocking effect `open_telemetry` in block `pit_entry` falls back: a statement between @entry_call and the save point was added, removed or edited
```

Fixing the typo in `@box_call` resumes cleanly (`3 with edited text`), untouched `post_race` resumes
in place (`2 in unchanged blocks`), and the other three save points in `pit_entry`—saves taken
before the inserted line or after `open_telemetry`—resume as `3 relocated` because Recite finds them
by their stable IDs. Only a player who saved while waiting on `open_telemetry` falls back, because
`@entry_limiter` was inserted between `@entry_call` and that effect.

To compare compiled files instead of git revisions, pass `--baseline shipped/dialogue.recitec
build/dialogue.recitec`. In CI, add `--check`, which fails while any save point falls back. When a
fallback is intended, acknowledge its block with `--allow-fallback pit_entry`. `--format json`
writes every save point with its outcome.

Name the release once in `recite.project.toml`, and `save impact`, `watch`, Writer and the language
server all compare against it:

```toml title="recite.project.toml"
[saves]
baseline = "v1.2.0"
```

The baseline is a git revision or a compiled asset path relative to the project. With it set,
`recite save impact --check .` needs no `--since`, and `recite watch .` prints the same report after
each rebuild. `--baseline` and `--since` still override it for one run.

Writer and the language server read it too. Each time you save, they build the project in the
background and mark every block where saves would fall back, showing how many save points fall back
and why. The language server reports `RECITE_SAVE001` on each of those blocks, and on the manifest's
scene for a removed block. In Writer, you can name the release under **Players' saves** in Project
settings.

## Restore saves in your game

Every adapter restores against the current asset and lets you bound how far a save may move with a
maximum level (`relocated` by default accepts any deterministic resume; `exact` accepts only the
original asset):

| Target    | Call                                                                                 | Outcome                                                                       |
| --------- | ------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------- |
| **Bevy**  | `ReciteRequest::Restore(ReciteRestore::new(asset, snapshot))`                        | `ReciteOutputValue::Resumed { report, events }` or `ResumeFallback(fallback)` |
| **Godot** | `restore()` or `restore_with_options(asset, bytes, variant, "relocated")`            | `result.restore_outcome()` (`resumed` or `fallback`)                          |
| **Unity** | `ReciteDialogueService.Resume(asset, snapshot)` or `ReciteDialogueRunner.Restore`    | `ReciteRestoreResult` / `ResumeFallback` event                                |
| **C ABI** | `recite_session_prepare_resume` or `recite_session_resume` (`RECITE_RESUME_LEVEL_*`) | MessagePack report with the same fields                                       |
| **Rust**  | `resume_session_messagepack` (in `recite_runtime::resume`)                           | Structured resume report or fallback                                          |

Older exact-only APIs (`recite_session_prepare_restore`, Unity's `Restore` without resume level)
still reject any changed asset.

## Handle a fallback

A fallback names the block the player saved in, whether that block still exists, and why the save
could not resume, alongside the effects already queued before the save. A clean policy:

1. Reconcile the pending blocking effect, if any—the conversation was waiting on it.
2. If the block still exists, restart it (`ResumeFallback::restart_block` in Rust restarts in the
   saved locale). Otherwise end the conversation and leave the player in gameplay.
3. Apply the queued deferred effects. Because restarting the block replays statements before the
   save point, any deferred effect earlier in that block will be emitted again when the restarted
   conversation ends—either apply only the saved effects the replay won't re-emit, or make deferred
   effects idempotent.
4. Log the fallback reason so support reports match up with the patch.

## Investigate a player's save

`recite save inspect player.sav` shows what a save holds without running the game: the block, the
point inside it, a waiting prompt or effect, and any deferred effects. Add `--asset patched.recitec`
to see how that save restores against a build. The output contains stable IDs and effect names, but
no line text.
