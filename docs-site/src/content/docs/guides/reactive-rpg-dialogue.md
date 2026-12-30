---
title: Writing reactive RPG dialogue
description: Build a harbour conversation that reads quest state, resolves a skill check and keeps player scrollback.
---

At the harbour gate, a sailor can spot a new rope without knowing how to loosen the knot. The
[harbour project][project] uses two checks for this. One adds a line as you arrive. The other waits
for you to offer to help. The CLI and a headless Bevy app run the same scene.

## Read the game and ask it to act

The [scene][scene] starts at `harbour_gate`. In this shortened opening, the game answers two
independent questions. A skilled sailor travelling with Ives sees both lines.

```recite
:if seamanship_at_least(3)
  > speaker=narrator @fresh_rope
    Someone has replaced the rope.
:if companion_present(ives)
  > speaker=ives @ives_interjection
    You still owe me a boot for that step.
```

The keeper's next line depends on a missing lantern. The game supplies the quest state, and `:match
lantern_stage()` covers every value in the [schema][schema] (`unassigned`, `searching` and
`returned`).

Choosing `try_knot` sends the player to this block. The game resolves the check and saves the result
before acknowledging the blocking effect. Only then does Recite ask `knot_result()`.

```recite
:: harbour_knot speaker=keeper
! blocking try_harbour_knot(4)
:match knot_result()
  :case passed
    > @knot_passed
      There. You left enough slack to pull it free. Most folk just pull harder.
  :case failed
    > @knot_failed
      Leave it. A wet rope can take the skin off your hands before you feel it.
-> harbour_hub
```

The [Bevy host][host] starts the player at skill 3. They spot the rope but fail the check at
difficulty 4. The example raises their skill before saving with the effect still pending. When
Recite sends that request again on load, the game recognises its saved receipt and reuses the
failure. A new attempt can succeed.

## Remember a question

When the player chooses `ask_seal`, the game handles `remember_topic(seal)` by saving the stable
topic key before acknowledgement. On a return visit, `:if not asked(seal)` omits the wax hint. The
choice shares a prompt with repeatable questions, so `requires=(not asked(seal))` keeps its wording
visible and locks it. To omit a whole prompt, put the prompt inside the conditional branch. To keep
an option visible among its neighbours, give it a requirement. Asking about the tide stays
repeatable and `leave_gate` ends the conversation.

[Remember visits and topics](/guides/visit-history/) uses the same save and receipt pattern for a
different hub. Each game decides which topics characters share and what counts as a visit.

## Test the scene and check the recordings

With the CLI installed, run the checks in a copy of the project. Start at the root of the checkout.

```sh
work=$(mktemp -d)
cp -R fixtures/realistic/reactive-harbour/. "$work"
(
  cd "$work" || exit 1
  recite compile
  recite catalog status --check
  recite coverage
  recite trace --fixture tests/returned-fr.toml
  recite recording status
  recite recording status --locale fr
)
```

The three [fixtures][fixtures] visit every block, line, choice and branch arm across the source and
French runs. Their game answers are scripted, so the coverage is repeatable. `locales/fr.po`
translates lines and choices against their stable IDs. A synthetic take marks the English greeting
as recorded. The French greeting still needs a take, and the rope observation is intentionally
unvoiced in both languages.

## Keep the dialogue the player saw

Run the [headless Bevy example][example] from the checkout.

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
nothing to the log.

The first accepted opt-in choice creates the message queue. If your system reads it every frame,
register it at startup with `app.add_message::<ReciteChoiceAccepted>()` as the example does.
Ordinary `SelectChoice` works without a scrollback.

Store final text, speaker and locale as displayed. If the player heard voice, keep a reference your
game can resolve. The example changes the keeper's display name and plays the return visit in
French. The earlier English entries keep their original text and speaker. Reads and pages use those
saved values directly, so they work even after the dialogue session ends.

For example, given the occurrence of the French departure, find the previous decision and read up to
three entries before it, newest first.

```rust
let before = Some(departure);
let decision = history
    .previous_decision(before)?;
if let Some(reply) = decision {
    let at = Some(reply.occurrence());
    println!("{}", reply.displayed().text);
    for entry in history.backward(at, 3)? {
        println!("{}", entry.displayed().text);
    }
}
```

The previous response is still “I'd better go.” Use `forward` to page towards the present. If
retention has removed the cursor, handle `ScrollbackError::StaleOccurrence` by offering to start
again at the oldest retained entry.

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
