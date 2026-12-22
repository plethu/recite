---
title: Engine adapters
description: Use Recite dialogue in Bevy, Godot, Unity, JavaScript or anything that can call C.
---

Recite compiles dialogue to `.recitec` assets. Each adapter loads those assets, runs deterministic
traversal, and exchanges structured events with your game code—leaving UI, game state, effect
handling, and save files to you.

<figure class="doc-diagram">
  <figcaption>Runtime boundary</figcaption>
  <div class="doc-boundary">
    <div class="doc-node doc-node-stamp">
      <strong>Recite adapter</strong>
      <span>.recitec &amp; PO catalogues</span>
      <span>pure traversal</span>
      <span>revision pinning</span>
    </div>
    <div class="doc-channels">
      <span class="doc-channel doc-channel-teal">lines · choices · effects · save →</span>
      <span class="doc-channel doc-channel-plum">← conditions · choice ID · ack</span>
    </div>
    <div class="doc-node doc-node-box">
      <strong>Your game</strong>
      <span>game state &amp; saves</span>
      <span>UI &amp; audio</span>
      <span>effect handlers</span>
    </div>
  </div>
</figure>

## Engines and runtimes

| Engine         | Tested versions &amp; targets                                        | Asset reload          | Schema export                              | Guide                               |
| -------------- | -------------------------------------------------------------------- | --------------------- | ------------------------------------------ | ----------------------------------- |
| **Bevy**       | Bevy 0.20, from 0.20.1 (headless / CPU-only Rust)                    | `AssetServer::reload` | `ReciteSchema` builder / macro             | [Bevy](/adapters/bevy/)             |
| **Godot**      | Godot `4.6.3` (Linux x86_64 GDExtension)                             | Editor reimport       | **Project → Tools → Export Recite Schema** | [Godot](/adapters/godot/)           |
| **Unity**      | Unity `6000.7.0b2` (IL2CPP) &amp; `2022.3.62f3` (Mono), Linux x86_64 | Editor reimport       | **Tools &gt; Recite &gt; Export Schema**   | [Unity](/adapters/unity/)           |
| **JavaScript** | Node `24.18`, Bun `1.4.3`, workerd; Chromium, Firefox and WebKit     | Load the new bytes    | Write the schema by hand                   | [JavaScript](/adapters/javascript/) |
| **C**          | Any host that can call a C library                                   | Load the new bytes    | Write the schema by hand                   | [C](/adapters/c/)                   |

## Shared lifecycle rules

Every adapter follows the same revision and compatibility contract:

- **Active sessions stay pinned by default.** Rebuilding and reimporting a `.recitec` file gives the
  new version to the *next* session. In [Bevy](/adapters/bevy/#reload-dialogue-while-playing), you
  can opt in to moving a running session across.
- **Failed imports keep the last valid asset.** A malformed `.recitec` reports a structured error
  and leaves the previous valid revision usable.
- **Identity is content-based.** Moving or renaming a `.recitec` file does not break saves; changing
  authored Recite IDs does. See [Patching a shipped game](/guides/patching-saves/).
- **A waiting prompt is re-checked when you ask.** Recite checks each choice's `requires=` when the
  scene reaches the prompt. If your game's state changes while the prompt is on screen, for example
  when it applies an immediate effect that arrived with the prompt, re-check the prompt to get it
  back with the choices your game allows now: `ReciteRequest::RecheckPrompt` in Bevy,
  `recheck_prompt()` in Godot, `RecheckPrompt()` in Unity, `recheckPrompt()` in JavaScript and
  `recite_session_recheck_prompt` in C.
- **Source freshness lives in the CLI.** Compiled bytes alone cannot tell whether `.recite` source
  or schema files changed on disk—run `recite project validate --fresh` in your authoring project or
  CI.

Follow the [edit and refresh walkthrough](/adapters/authoring/) to try the full edit, watch,
reimport, and session-restart loop.
