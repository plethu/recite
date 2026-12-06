---
title: Bevy
description: Load compiled Recite dialogue and drive a single session in Bevy 0.20.
---

`recite-bevy` is a Bevy 0.20.1 companion for compiled `.recitec` assets. It uses Bevy's app, ECS,
asset, and reflection crates. The library brings no renderer, window, audio, or UI dependency; game
code chooses presentation and executes effects. The plugin can run in a headless `App`.

The
[headless example](https://github.com/plethu/recite/blob/main/crates/recite-bevy/examples/headless_dialogue.rs)
runs from the repository with `cargo run -p recite-bevy --example headless_dialogue`. It uses the
compiler as an authoring-only dev dependency; the shipped library loads compiled assets.

## Setup

Add `RecitePlugin` after Bevy's `AssetPlugin`. `DefaultPlugins` includes the asset plugin. A
headless app can use `TaskPoolPlugin`, `AssetPlugin`, and `RecitePlugin` in that order.
`TaskPoolPlugin` is needed when an `AssetServer` reads from disk; manually inserted assets do not
use the IO pool.

```rust
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::AssetPlugin;
use recite_bevy::RecitePlugin;

let mut app = App::new();
app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), RecitePlugin));
```

Load `.recitec` through `AssetServer::load::<ReciteDialogueAsset>(path)`. Wait for
`ReciteAssetStatus` with `ReciteAssetImport::Accepted` before sending a start request. A rejected
load emits a typed `AdapterError`, the attempted asset path, and the retained revision if one
exists. The accepted revision contains both the authored Recite asset ID and its canonical compiled
content fingerprint; these are separate from Bevy's `AssetId` and `Entity` values. For headless
tests or host-managed bytes, you can construct an asset directly with
`ReciteDialogueAsset::from_bytes`.

The singleton `ReciteOwner` resource holds one active dialogue session. Send `ReciteRequest::Start {
asset, block_id, locale, variant }`, then `SelectChoice(ChoiceId)`, `AcknowledgeEffect { effect:
EffectId, ack: EffectAck }`, `Snapshot`, `Restore`, or `End`. Selection and acknowledgement require
stable authored IDs. A second start or an operation without a session emits a
`ReciteOutputValue::Error` with a stable error category. `Snapshot` returns opaque Recite session
bytes; save game state separately and provide caller-owned interpolation values again after restore.
`Restore { asset, snapshot, variant, options }` restores against the asset's current revision and
emits `Resumed { report, events }` or `ResumeFallback(fallback)`; see
[Patching a shipped game](/guides/patching-saves/).

Requests are processed in message order during `Update`. Every operation emits one `ReciteOutput`
with a monotonic sequence and either an ordered batch or a structured error. The shared driver
drains synchronously through lines and immediate effects until a prompt, blocking effect, end, or
error. On failure it commits no partial traversal batch. `ReciteSet` orders `PrepareContext`,
`ProcessRequests`, and `Output`; register game context producers before `ProcessRequests` and output
consumers in `Output` or after it. On an idle frame, the request queue is empty and no dialogue
traversal runs.

Register pure typed Rust condition handlers in `ReciteConditions`. Each handler receives a read-only
`&World` and a `ConditionQuery`; it must return a `ConditionValue` or a typed
`ConditionEvaluationError`. Keep queries deterministic without mutating game state. Game systems
observe generic `DialogueEvent::Effect` requests, convert them to their own typed effect commands if
useful, execute the game action, then acknowledge blocking effects with `EffectAck::Completed` or
`EffectAck::Failed { reason }`. Recite does not perform the action.

Import gettext PO text with `ReciteCatalog.0.import_po(locale, path, text)`; the shared parser
validates and applies each document transactionally. You can also insert entries directly. The
catalogue is borrowed on every operation, so replacing this resource changes the next operation of
an active session. The session locale is set explicitly at start (`None` uses authored source text),
and any grammatical variant is supplied at start or restore. `ReciteInterpolation` carries typed
caller values for placeholders; it is separate from the serialised session. Line and choice outputs
retain source text, localised text, stable IDs, metadata, and structured plural provenance. If a
catalogue is absent, the source text remains available. Check for malformed PO input in authoring or
import code before replacing the catalogue.

## Schema and authoring refresh

Declare schema-owned conditions, effects, speakers, and other domains with `ReciteSchema`'s typed
builder or `recite_schema!` macro, then call
`export_json_with_producer(ProducerIdentity::new("bevy", stable_id)?)`. Choose an ID owned by the
registration asset, independent of its filesystem path. `export_json()` is a lower-level unowned
export; it does not stamp native producer identity or input freshness. Both delegate to the
canonical serialiser and validator used by Recite core; the compiler, CLI, and LSP consume that
generated manifest. For a host-owned TOML transport, run `recite schema export --schema schema.toml
--output schema.json --producer-kind bevy --producer-id stable_id` instead.

After exporting the schema and rebuilding with `recite watch <project-root>`, explicitly call
`AssetServer::reload(path)`: this crate's CPU-only default dependencies do not enable automatic file
watching. Wait for `ReciteAssetImport::Accepted` before starting against the rebuilt revision. The
active session retains its original asset, even at a prompt or blocking effect. A rejected refresh
reports its error and retains the last accepted revision. See the
[shared authoring walkthrough](/adapters/authoring/) for the full edit/import/restart loop.

Source and schema freshness is separate from compiled revision compatibility. When the game sees
only `.recitec` bytes, freshness is reported explicitly as `ReciteAssetFreshness::Unavailable`. Run
`recite project validate --fresh <project-root>` where current source and schema inputs are visible.
A compiled asset that fails import validation cannot start a session. Asset replacement and locale
catalogue replacement during a session are independent; the compiled dialogue revision never swaps
in place.

## Compatibility and evidence

The crate pins Bevy `=0.20.1`. Its
[package guide](https://github.com/plethu/recite/blob/main/crates/recite-bevy/README.md) owns
conformance coverage, performance probes and clean-consumer verification. The adapter does not
provide presentation projection.

Use a repository path dependency until publication. Follow the package guide's
[installation and upgrade procedure](https://github.com/plethu/recite/blob/main/crates/recite-bevy/README.md#installing-and-upgrading),
including save compatibility checks.
