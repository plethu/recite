---
title: Writing reactive RPG dialogue
description: Build a harbour conversation that reads quest state, resolves a skill check and keeps player scrollback.
---

At the harbour gate, a missing lantern changes what the keeper tells you. A sailor notices fresh
rope, Ives has something to say if she's with you, and the keeper has a question menu you can return
to after each answer. The same [harbour project][project] runs through the CLI and a headless Bevy
app.

## Read the game and ask it to act

The [scene][scene] starts at `harbour_gate`. Its `:match lantern_stage()` covers all three states
declared in the [schema][schema]: `unassigned`, `searching` and `returned`. The game supplies the
current state. `seamanship_at_least(3)` adds the rope observation, and `companion_present(ives)`
adds Ives's interjection.

Choosing `try_knot` requests the blocking effect `try_harbour_knot(4)`. The game resolves the skill
check and saves the result before acknowledging the request. Recite then asks `knot_result()` and
takes the matching arm. Both results lead back to the hub. On load, a pending effect can arrive
again. The [Bevy host][host] recognises the saved receipt, reuses the result and acknowledges the
request without attempting the knot again.

The same pattern lets `ask_seal` remember its answer. `remember_topic(seal)` writes the stable topic
key into the game's save before acknowledgement. On a return visit, `:if not asked(seal)` omits the
wax hint. The choice shares a prompt with repeatable questions, so `requires=(not asked(seal))`
keeps its wording visible and locks it. To omit a whole prompt, put the prompt inside the
conditional branch. To keep an option visible among its neighbours, give it a requirement. Asking
about the tide stays repeatable and `leave_gate` ends the conversation.

[Remember visits and topics](/guides/visit-history/) uses the same save and receipt pattern for a
different hub. Each game decides which topics characters share and what counts as a visit.

## Test the scene and check the recordings

From the checkout, run these commands in a copy of the project so the build stays out of the
fixture:

```sh
work=$(mktemp -d)
cp -R fixtures/realistic/reactive-harbour/. "$work"
cd "$work"
recite compile
recite catalog status --check
recite coverage
recite trace --fixture tests/returned-fr.toml
recite recording status
recite recording status --locale fr
```

The three [fixtures][fixtures] visit every block, line, choice and branch arm across the source and
French runs. Their game answers are scripted, so the coverage is repeatable. `locales/fr.po`
translates lines and choices against their stable IDs. The source recording manifest has a current
take for the greeting. The French greeting still needs a take, and the rope observation is
intentionally unvoiced in both languages. Translation and recording status are useful at different
points in the same production workflow.

## Keep the dialogue the player saw

Run the [headless Bevy example][example] from the checkout:

```sh
cargo run -p recite-bevy --example reactive_harbour
```

Bevy receives ordered output batches. The host queues their lines, including the prompt lead-in, and
confirms each when it reaches the player. Give each visible item one presentation slot and reuse it
if its confirmation callback fires again. A refresh of a prompt already on screen keeps its existing
lead-in. A fresh visit to that prompt produces a new occurrence with the same authored ID.

Keep the displayed response when sending `SelectChoiceForScrollback`. Bevy sends a
`ReciteChoiceAccepted` on success, paired with the ordinary output by session and sequence. The
presentation owner drains that message and uses its proof to record the response. If an echo is how
the response reaches the player, confirm it there once. An offer or rejected choice contributes
nothing to the log. Ordinary `SelectChoice` works without a scrollback.

Store final text, speaker and locale as displayed. If the player heard voice, keep a reference your
game can resolve. The example changes the keeper's display name and plays the return visit in
French. The earlier English entries keep their original text and speaker. Reads and pages use those
saved values directly, so they work even after the dialogue session ends.

The game chooses retention and saves the scrollback alongside its own state, pending presentation
queue and Recite session bytes. Loading the saved game restores the queued lines and prompt
presentation, and uses a fresh history branch for new entries. Allocate branch IDs outside
rewindable state so an old handle can never refer to a different occurrence.

A remembered topic changes the keeper's next visit. Scrollback lets the player reread what they saw.
Read flags are another game policy, for example whether fast-forward stops at a line the player has
only read in another language. Paging to an earlier decision just reads its response. Returning to
that point to choose again would require a checkpoint that can restore both the game and the
conversation.

[project]: https://github.com/plethu/recite/tree/main/fixtures/realistic/reactive-harbour
[scene]: https://github.com/plethu/recite/blob/main/fixtures/realistic/reactive-harbour/scenes/harbour.recite
[schema]: https://github.com/plethu/recite/blob/main/fixtures/realistic/reactive-harbour/schema/harbour.json
[fixtures]: https://github.com/plethu/recite/tree/main/fixtures/realistic/reactive-harbour/tests
[host]: https://github.com/plethu/recite/tree/main/crates/recite-bevy/examples/reactive_harbour
[example]: https://github.com/plethu/recite/blob/main/crates/recite-bevy/examples/reactive_harbour.rs
