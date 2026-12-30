---
title: Bevy
description: Load compiled Recite dialogue and drive a session in Bevy 0.20.
---

`recite-bevy` integrates compiled `.recitec` assets with Bevy 0.20, from 0.20.1. It depends only on
Bevy's app, ECS, asset, and reflection crates—no renderer, window, audio, or UI—so it works
identically in a full game and in headless tests.

## Install

Until the workspace crates are published to crates.io, depend on `recite-bevy` by path from a
checkout:

```toml title="Cargo.toml"
[dependencies]
recite-bevy = { path = "../recite/crates/recite-bevy" }
```

To try the full working example from a checkout:

```sh
cargo run -p recite-bevy --example headless_dialogue
```

[Writing reactive RPG dialogue](/guides/reactive-rpg-dialogue/) runs a quest hub with typed
handlers, saves and player scrollback in a headless Bevy app.

To see dialogue on screen, run the visual example, which shows a `bevy_ui` dialogue box with the
speaker, the line and numbered choices (it is a separate Cargo workspace, so its first build
compiles Bevy's renderer):

```sh
cargo run --manifest-path examples/bevy/visual-dialogue/Cargo.toml
```

## Plugin and frame order

Add `RecitePlugin` after `AssetPlugin` (`DefaultPlugins` already includes `AssetPlugin`; a headless
`App` adds `TaskPoolPlugin` when loading from disk):

```rust
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::AssetPlugin;
use recite_bevy::RecitePlugin;

let mut app = App::new();
app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), RecitePlugin));
```

Requests run in message order during `Update` across three ordered `ReciteSet` phases. On idle
frames with no queued requests, no traversal runs.

<figure class="doc-diagram">
  <figcaption>Bevy Update schedule (ReciteSet)</figcaption>
  <div class="doc-flow">
    <div class="doc-node">
      <strong>1. PrepareContext</strong>
      <span>update conditions, catalogues, and placeholders</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-stamp">
      <strong>2. ProcessRequests</strong>
      <span>drain ReciteRequest · emit ReciteOutput</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-box">
      <strong>3. Output</strong>
      <span>read ReciteOutput · render UI &amp; run effects</span>
    </div>
  </div>
</figure>

## Run a session

Load a `.recitec` through `AssetServer::load::<ReciteDialogueAsset>(path)`, or add one built with
`ReciteDialogueAsset::from_bytes` to `Assets`. Either way, wait for `ReciteAssetImport::Accepted` in
`ReciteAssetStatus` (which arrives a frame after the asset) before starting a session. Then drive
the session by sending `ReciteRequest` messages and reading `ReciteOutput`:

```rust
use bevy_ecs::prelude::*;
use recite_bevy::{ReciteOutput, ReciteOutputValue};
use recite_runtime::DialogueEvent;

fn show_dialogue(mut outputs: MessageReader<ReciteOutput>) {
    for output in outputs.read() {
        let ReciteOutputValue::Dialogue(events) = &output.value else {
            continue;
        };
        for event in events {
            match event {
                DialogueEvent::Line(line) => println!("{}", line.text),
                DialogueEvent::Prompt { choices, .. } => {
                    // Present choices to the player, then send ReciteRequest::SelectChoice(choice.id).
                    let _ = choices;
                }
                _ => {}
            }
        }
    }
}
```

### Read one kind of output

If your system matches a single kind of event in `ReciteOutput` or `ReciteSessionOutput`, replace
that match with a reader for the corresponding message. `RecitePlugin` registers all six queues. A
reader in `ReciteSet::Output` sees messages in the update that produced them.

```rust
use bevy_app::{App, Update};
use bevy_ecs::{message::MessageReader, schedule::IntoScheduleConfigs};
use recite_bevy::{ReciteLineMessage, ReciteSet};

fn show_lines(mut lines: MessageReader<ReciteLineMessage>) {
    for message in lines.read() {
        if message.session.is_none() {
            println!("{}", message.line.text);
        }
    }
}

fn install_line_reader(app: &mut App) {
    app.add_systems(Update, show_lines.in_set(ReciteSet::Output));
}
```

Call `install_line_reader` on the app that has `RecitePlugin`.

| Message                       | What it carries                                                            |
| ----------------------------- | -------------------------------------------------------------------------- |
| `ReciteLineMessage`           | A standalone line.                                                         |
| `RecitePromptMessage`         | Choices and the prompt’s optional line.                                    |
| `ReciteEffectMessage`         | An immediate or blocking effect request.                                   |
| `ReciteEndingMessage`         | A dialogue ending and its deferred effects.                                |
| `ReciteErrorMessage`          | An output error and its optional asset handle ID, including reload errors. |
| `ReciteResumeFallbackMessage` | The fallback from an attempt to restore a saved session.                   |

Each message has a session (`None` for the main conversation) and the same `OutputSequence` as its
batch. Line, prompt, effect, and ending messages also carry a zero-based `OutputPosition` within
that batch. A prompt’s line belongs to the prompt. Deferred effects belong to the ending. These four
queues project the events in `Dialogue` and `Resumed` batches. Snapshots, explicit `End` replies,
successful reloads, and reload fallbacks are available through the batch readers. Missing-session
replies still arrive through `ReciteSessionMissing`.

Each typed reader sees writes in order. During an update the main conversation’s requests run first,
then entity requests, then acknowledgements from typed effect handlers, then debug reloads. For
exact order across kinds within a session, read the ordered batches from `ReciteOutput` or
`ReciteSessionOutput`. Sequence numbers are per session. Choose one reader path for each action to
avoid presenting it twice. Registered effect handlers still run from the ordered batches. Use effect
messages to observe those requests, or to handle effects the adapter leaves to your game.

### Effects and conditions

Write each effect and condition as a Rust type with its arguments as fields, and add a handler:

```rust
use bevy_app::App;
use bevy_ecs::prelude::*;
use recite_bevy::{
    ReciteAppExt, ReciteCondition, ReciteConditionCall, ReciteEffect, ReciteEffectCall,
};

#[derive(ReciteCondition)]
struct HasItem {
    item: String,
}

#[derive(ReciteEffect)]
#[recite(blocking)]
struct GrantItem {
    item: String,
    count: i64,
}

#[derive(Resource, Default)]
struct Inventory(Vec<String>);

fn has_item(call: &ReciteConditionCall<HasItem>) -> bool {
    call.world.resource::<Inventory>().0.contains(&call.condition.item)
}

fn grant_item(
    In(call): In<ReciteEffectCall<GrantItem>>,
    mut inventory: ResMut<Inventory>,
    mut commands: Commands,
) {
    for _ in 0..call.effect.count {
        inventory.0.push(call.effect.item.clone());
    }
    call.ack.complete(&mut commands);
}

fn add_handlers(app: &mut App) {
    app.init_resource::<Inventory>()
        .add_recite_condition(has_item)
        .add_recite_effect(grant_item);
}
```

Dialogue calls these as `:if has_item("lamp")` and `! blocking grant_item("lamp", 2)`. A blocking
effect pauses the conversation until you complete `ack`. To wait for an animation, keep `ack` in a
component until it ends.

When a `.recitec` loads, Recite logs an error for any effect or condition with no handler or
mismatched arguments. In tests, check that `unhandled_calls(world, asset)` is empty. If an effect
can't be handled, Recite sends `ReciteEffectFailed` and the conversation continues.

If a call takes two arguments of the same type,
[name them](/reference/source-format/#naming-arguments) in dialogue so reordering the fields can't
swap them.

| Type or attribute                                | Use                                                                           |
| ------------------------------------------------ | ----------------------------------------------------------------------------- |
| `#[recite(immediate)]`, `blocking` or `deferred` | How the effect runs. List more than one if dialogue can choose.               |
| `#[recite(name = "…")]`                          | Dialogue name, when it differs from the snake-case Rust name.                 |
| `#[recite(returns = Mood)]`                      | Answers a condition with an enum instead of `bool`.                           |
| `#[derive(ReciteSymbols)]`                       | Allows an enum as an argument or answer.                                      |
| `#[derive(ReciteId)]`                            | Treats a `String` wrapper struct as an ID from the registry set by `name`.    |
| `app.leave_recite_effect("…")`                   | Leaves an effect for your system to read from `ReciteOutput` and acknowledge. |

You can still match effects in `ReciteOutput` and register conditions in `ReciteConditions` by name.
Once you add a typed effect, list the others with `leave_recite_effect`.

### Core resources and messages

| Type                                          | Role                                                                                                                                                                            |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ReciteOwner`                                 | Singleton resource owning the main conversation's session.                                                                                                                      |
| `ReciteRequest`                               | `Start(ReciteStart)` (or `ReciteRequest::start(handle)`), `SelectChoice(ChoiceId)`, `RecheckPrompt`, `AcknowledgeEffect`, `Snapshot`, `Restore(ReciteRestore)`, `End`.          |
| `ReciteOutput`                                | Ordered response with monotonic sequence (`Dialogue`, `Snapshot`, `Resumed`, `ResumeFallback`, `Reloaded`, `ReloadFallback`, `Error`).                                          |
| `ReciteConditions`                            | Pure read-only condition callbacks (`(&World, &ConditionQuery) -> Result<ConditionValue, ConditionEvaluationError>`). `register_with_session` also passes the session's entity. |
| `ReciteCatalog`                               | Optional gettext PO catalogues (`ReciteCatalog.0.import_po(locale, path, text)`), borrowed on every step.                                                                       |
| `ReciteInterpolation`                         | Caller-owned placeholder values (kept separate from serialised saves).                                                                                                          |
| `ReciteAssetStatus`                           | Emits `ReciteAssetImport::Accepted` or `Rejected` with content fingerprints and retained revisions.                                                                             |
| `ReciteSession`                               | Component holding an extra session.                                                                                                                                             |
| `ReciteSessionRequest`, `ReciteSessionOutput` | A `ReciteRequest` for, or output from, the session on the named entity.                                                                                                         |
| `ReciteSessionMissing`                        | Hands back a request whose entity has no session.                                                                                                                               |
| `ReciteSessionInterpolation`                  | Component holding a session's own placeholder values, used before `ReciteInterpolation`.                                                                                        |

### More than one session at a time

To play barks or other dialogue during the main conversation, spawn a `ReciteSession` on its own
entity:

```rust
use bevy_asset::Handle;
use bevy_ecs::prelude::*;
use recite_bevy::{
    ReciteDialogueAsset, ReciteOutputValue, ReciteRequest, ReciteSession, ReciteSessionOutput,
    ReciteSessionRequest,
};
use recite_runtime::{DialogueEvent, EffectAck, EffectMode};

fn bark(commands: &mut Commands, speaker: Entity, dialogue: Handle<ReciteDialogueAsset>) {
    let session = commands
        .spawn((ReciteSession::default(), ChildOf(speaker)))
        .id();
    let start = ReciteRequest::start(dialogue);
    // A `MessageWriter` could send this before the entity exists.
    commands.write_message(ReciteSessionRequest::new(session, start));
}

fn handle_barks(
    mut commands: Commands,
    mut outputs: MessageReader<ReciteSessionOutput>,
    mut requests: MessageWriter<ReciteSessionRequest>,
) {
    for output in outputs.read() {
        let ReciteOutputValue::Dialogue(events) = &output.value else {
            continue;
        };
        for event in events {
            match event {
                DialogueEvent::Line(line) => println!("{}", line.text),
                DialogueEvent::Effect(effect) if effect.mode == EffectMode::Blocking => {
                    let ack = ReciteRequest::AcknowledgeEffect {
                        effect: effect.id.clone(),
                        ack: EffectAck::Completed,
                    };
                    requests.write(ReciteSessionRequest::new(output.session, ack));
                }
                DialogueEvent::End { .. } => commands.entity(output.session).try_despawn(),
                _ => {}
            }
        }
    }
}
```

Two sessions can share effect IDs, so acknowledge each effect on the session its output names. Save
each session with `ReciteSession::snapshot()` under an ID of your own, since entity IDs change
between runs.

### Saving and restoring

Send `ReciteRequest::Snapshot` to obtain opaque session bytes (`ReciteOutputValue::Snapshot`) and
store them alongside your game save. On load, repopulate `ReciteInterpolation` and send:

```rust
let mut restore = ReciteRestore::new(handle.clone(), saved_bytes);
restore.variant = Some("formal".to_owned());
requests.write(ReciteRequest::Restore(restore));
```

Restore emits `ReciteOutputValue::Resumed { report, events }` or
`ReciteOutputValue::ResumeFallback(fallback)`. See
[Patching a shipped game](/guides/patching-saves/).

### Reloading a running session

In debug builds, when Bevy reloads a `.recitec`, Recite continues any running conversation from the
same line using the new file. It sends `ReciteOutputValue::Reloaded` with the current lines and
choices in `events`. Use their IDs to replace the text on screen. If Recite can't find the same spot
in the new file, the conversation continues with the old text until you start it again.

## Schema export and refresh

Declare effect and condition types, speakers and registries with `ReciteSchema`. Export the manifest
with a stable producer ID independent of filesystem paths:

```rust
use recite_bevy::ReciteSchema;
use recite_core::schema::ProducerIdentity;

let mut schema = ReciteSchema::new();
schema.declare_condition::<HasItem>()?;
schema.declare_effect::<GrantItem>()?;

let json = schema.export_json_with_producer(
    ProducerIdentity::new("bevy", "my-game/dialogue-schema")?,
)?;
```

Because `recite-bevy`'s default CPU-only build does not enable Bevy's file watcher, call
`AssetServer::reload(path)` after `recite watch` rebuilds an asset and wait for
`ReciteAssetImport::Accepted`. See [shared lifecycle rules](/adapters/#shared-lifecycle-rules) and
the [edit and refresh walkthrough](/adapters/authoring/).

## Upgrading

Keep `recite-bevy` and the other Recite crates on the same release. Any Bevy 0.20 patch from 0.20.1
works; a new Bevy minor version needs a `recite-bevy` release for it. After upgrading, re-export
your schema manifest, rebuild `.recitec` assets, run `recite project validate --fresh`, and check
save compatibility with `recite save impact --since`.
