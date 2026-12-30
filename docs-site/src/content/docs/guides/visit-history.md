---
title: Remember visits and topics
description: Build a conversation hub that remembers questions across visits and saves.
---

The harbour clerk changes their greeting when the player comes back. They offer a chart until the
player has seen it, lock the beacon question after answering it, and repeat the answer about the
next crossing as often as asked.

The Rust host keeps a visit count and a set of answered topics in the player's save. At this desk,
an arrival counts as a visit. Asking another question takes the player back to the topic menu
without counting another arrival.

## Write the hub

The [harbour scene][scene] marks the arrival with a blocking effect. The host updates the count and
acknowledges the effect before Recite asks for the greeting condition.

```recite
:: harbour_desk default speaker=clerk
! blocking record_desk_visit()
:if returning_to_desk()
  > @harbour_return
    Back already? The tide hasn't turned.
:else
  > @harbour_first
    Morning. The ferry leaves from the lower steps.
```

The [schema][schema] declares the Boolean queries `returning_to_desk()` and `asked(topic)` and the
blocking effects `record_desk_visit()` and `remember_topic(topic)`. The host only reads history when
answering a query. The answer blocks for the chart and beacon call `remember_topic` before returning
to the questions, so the next query sees the update.

The chart has its own prompt inside `:if not asked(chart)`. After the player sees the chart, Recite
skips the entire branch, including the prompt and both its options. The beacon shares a prompt with
repeatable options. Its `requires=(not asked(beacon))` keeps the row visible and locks it. With the
0.3.x syntax, omit a whole prompt with `:if`, or use `requires` for a visible lock within a mixed
prompt. When a former Ink option was hidden, a visible lock changes what the player sees. See
[Ink conversion](/migration/ink/#variables) and the
[visibility-loss report](https://github.com/plethu/recite/issues/745). Keep each choice ID unique
when moving a question to its own prompt.

## Save the history

`chart` and `beacon` are stable keys in the schema's topic registry. The game uses them even if a
choice is reworded or moved to another block. This host scopes history to one desk in one game. For
several characters, choose whether a topic is shared across conversations or remembered per
character. Start a new game with an empty set and a zero count. If you rename or split a topic key,
migrate saved keys deliberately and keep the old meaning where it still applies.

Save the history and the Recite session together. The [Rust host][host] also saves a receipt for the
pending effect if it has already applied the change. On restore, Recite can emit that same request
again. The host recognises the receipt, acknowledges the request, and clears the receipt. A later
arrival increments the count again. The receipt belongs to that pending request in that session
because a fresh session can emit the same effect ID.

Write the history, receipt and session as one checkpoint. If your game stores effects outside that
checkpoint, persist each change and its receipt together so a restart between applying the effect
and acknowledging it can recover both. See [Patching a shipped game](/guides/patching-saves/) for
loading against a changed dialogue asset.

## Run it

From a Recite checkout with the CLI installed, compile the scene and play the
[full-hub fixture][fixture]:

```sh
recite compile fixtures/recite/valid/visit_history.recite \
  --schema fixtures/schema/valid/visit_history.json -o harbour.recitec
recite run harbour.recitec --block harbour_desk \
  --fixture fixtures/realistic/visit-history/full-hub.toml
recite trace harbour.recitec --block harbour_desk \
  --fixture fixtures/realistic/visit-history/full-hub.toml
recite coverage harbour.recitec --block harbour_desk \
  --fixture fixtures/realistic/visit-history/full-hub.toml
```

The fixture asks about the chart and beacon, checks the crossing, returns to the desk, asks about
the crossing again, and leaves. Each list supplies one answer per query, including repeated answers
when the beacon stays locked. The fixture supplies those answers directly and acknowledges the
blocking effects. Coverage reaches both greetings and every branch arm, with `skip_chart` offered
but unselected. See [Testing dialogue](/guides/testing-dialogue/) for coverage requirements and
fixture recording.

Run the same path with the Rust host to exercise the game history on disk. Give it a fresh save
path. It writes the checkpoint after applying the second visit, reads it back, and acknowledges the
replayed request. The final count is two.

```sh
cargo run -p recite-runtime --example visit_history -- harbour.recitec harbour-save.json
```

Run the fixture and host regressions from the checkout:

```sh
cargo test -p recite --test integration visit_history_fixture
cargo test -p recite-runtime --test integration visit_history
```

[scene]: https://github.com/plethu/recite/blob/main/fixtures/recite/valid/visit_history.recite
[schema]: https://github.com/plethu/recite/blob/main/fixtures/schema/valid/visit_history.json
[fixture]: https://github.com/plethu/recite/blob/main/fixtures/realistic/visit-history/full-hub.toml
[host]: https://github.com/plethu/recite/tree/main/crates/recite-runtime/examples/visit_history
