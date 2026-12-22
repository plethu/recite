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

Register pure condition handlers in `ReciteConditions` and load a `.recitec` through
`AssetServer::load::<ReciteDialogueAsset>(path)`, or add one built with
`ReciteDialogueAsset::from_bytes` to `Assets`. Either way, wait for `ReciteAssetImport::Accepted` in
`ReciteAssetStatus` (which arrives a frame after the asset) before starting a session. Then drive
the session by sending `ReciteRequest` messages and reading `ReciteOutput`:

```rust
use bevy_ecs::prelude::*;
use recite_bevy::{
    ReciteConditions, ReciteDialogueAsset, ReciteOutput, ReciteOutputValue, ReciteRequest,
};
use recite_core::{ChoiceId, LocaleId};
use recite_runtime::{ConditionValue, DialogueEvent, EffectAck, EffectMode};

#[derive(Resource)]
struct BoardingPass(bool);

fn register_conditions(mut conditions: ResMut<ReciteConditions>) {
    conditions.register("has_boarding_pass", |world, _query| {
        Ok(ConditionValue::Bool(world.resource::<BoardingPass>().0))
    });
}

fn handle_outputs(
    mut outputs: MessageReader<ReciteOutput>,
    mut requests: MessageWriter<ReciteRequest>,
) {
    for output in outputs.read() {
        let ReciteOutputValue::Dialogue(events) = &output.value else {
            continue;
        };
        for event in events {
            match event {
                DialogueEvent::Line(line) => println!("{}", line.text),
                DialogueEvent::Prompt { choices, .. } => {
                    // Present choices to the player, then send SelectChoice(choice.id).
                    let _ = choices;
                }
                DialogueEvent::Effect(effect) if effect.mode == EffectMode::Blocking => {
                    // Perform the game action, then acknowledge by stable effect ID.
                    requests.write(ReciteRequest::AcknowledgeEffect {
                        effect: effect.id.clone(),
                        ack: EffectAck::Completed,
                    });
                }
                DialogueEvent::End { deferred_effects } => {
                    // Run any deferred effects queued during the scene.
                    let _ = deferred_effects;
                }
                _ => {}
            }
        }
    }
}
```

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

### Reload dialogue while playing

You can reload dialogue into running conversations at the same point. Add `ReciteReloadPlugin` after
`RecitePlugin` in development builds:

```rust
app.add_plugins(RecitePlugin);
#[cfg(debug_assertions)]
app.add_plugins(ReciteReloadPlugin);
```

Enable Bevy's `file_watcher` feature to reload changed files automatically, or call
`AssetServer::reload(path)`.

When a conversation switches, Recite emits `ReciteOutputValue::Reloaded { report, events }`. Match
the updated lines and choices in `events` by ID to replace what's on screen. If an edit removed the
current point, Recite emits `ReciteOutputValue::ReloadFallback(fallback)` and the conversation keeps
the old version. The same goes for `ReciteOutputValue::Error`, for example when a new line needs a
value your game doesn't supply. Effects still in progress aren't requested again.

## Schema export and refresh

Declare conditions, effects, speakers, and registries with `ReciteSchema` (or `recite_schema!`) and
export the manifest with a stable producer ID independent of filesystem paths:

```rust
use recite_bevy::ReciteSchema;
use recite_core::schema::ProducerIdentity;

let mut schema = ReciteSchema::new();
schema.condition("has_boarding_pass")?.returns_bool();
let _ = schema.effect("unlock_airlock")?.blocking();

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
