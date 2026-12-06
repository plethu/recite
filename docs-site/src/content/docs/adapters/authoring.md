---
title: Edit and refresh dialogue
description: Try source diagnostics, watch builds, and a new dialogue revision in your engine.
---

An edit becomes playable after Recite compiles it and the engine imports the result. Running
conversations keep the revision they started with; new sessions pick up the rebuilt asset.

<figure class="doc-diagram">
  <figcaption>Edit, import, and session lifecycle</figcaption>
  <div class="doc-flow">
    <div class="doc-node">
      <strong>1. Edit .recite</strong>
      <span>LSP or Writer</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-stamp">
      <strong>2. recite watch</strong>
      <span>validate + compile</span>
      <span class="doc-branch-note">On failure: keeps previous .recitec</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-plate">
      <strong>3. Engine import</strong>
      <span>validates .recitec</span>
      <span class="doc-branch-note">On reject: keeps last valid revision</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-box">
      <strong>4. Sessions</strong>
      <span class="d-accent">Next session: uses new revision</span>
      <span>Active session: stays pinned to old</span>
    </div>
  </div>
</figure>

## Set up a small project

Install the CLI from the [install guide](/getting-started/install/) and add an adapter using the
[Bevy](/adapters/bevy/), [Godot](/adapters/godot/), or [Unity](/adapters/unity/) guide.

Create a directory inside the engine's asset tree (`assets/dialogue` in Bevy, `dialogue` in Godot,
or `Assets/Dialogue` in Unity) with this manifest:

```toml title="recite.project.toml"
format_version = 1

[[scenes]]
id = "refresh_demo"
asset = "build/dialogue.recitec"
block = "start"
participants = ["narrator"]
```

A scene may also carry an optional `title`, which Writer shows in place of its `id`.

Beside the manifest, create `main.recite`:

```recite title="main.recite"
:: start default speaker=narrator
> @ffee6p8
  The door is open.
? @rthh7ab
  Leave.
  -> END
```

Keep `@ffee6p8` and `@rthh7ab` intact when editing their wording; use `recite id assign` (or your
editor's quick fix) to fill in IDs for new lines. If your scene uses game conditions or effects,
export the engine's schema first and set `[project].schema` to its relative path.

## Watch an edit

From the directory holding `recite.project.toml`:

```sh
recite id check main.recite
recite watch .
```

Wait for the first build, load `build/dialogue.recitec` in your engine, start the `start` block, and
leave the conversation sitting at its choice prompt.

1. **Trigger a failed rebuild:** change `-> END` to `-> missing_block` and save. Both your editor
   LSP and the `watch` terminal report the missing target while leaving the working `.recitec`
   untouched.
2. **Publish a valid edit:** restore `-> END`, change the line to `The door is closed.`, and save.
   Wait for `watch` to rebuild, then refresh the asset in your engine:

| Engine    | Import the rebuilt asset                                                           | Start a new session                                                          |
| --------- | ---------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| **Bevy**  | Call `AssetServer::reload(path)` and wait for `ReciteAssetImport::Accepted`.       | Send `ReciteRequest::End`, then `ReciteRequest::Start` with the same handle. |
| **Godot** | Let the editor reimport the file; stop and rerun the scene to reload the Resource. | Start the dialogue through `ReciteDialogueNode`.                             |
| **Unity** | Return to the Editor (or run **Assets &gt; Refresh**).                             | Stop and re-enter Play Mode with `ReciteDialogueRunner`.                     |

The conversation already waiting at the prompt keeps working with `@rthh7ab`; the new session shows
`The door is closed.`

## Check freshness and saves

In a second terminal, run `recite project validate --fresh .` to verify that the compiled `.recitec`
matches your current source and schema files.

To see how a player save behaves across a dialogue edit—when it resumes in place versus when it
falls back—read [Patching a shipped game](/guides/patching-saves/) and check edits with `recite save
impact`.
