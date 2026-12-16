---
title: Authoring dialogue
description: Work from source edits through diagnostics, compilation, testing, and engine refresh.
---

Keep `.recite` source, schema sources (and exported manifests you review in diffs), PO catalogues,
and runtime fixtures in version control. Keep compiled `build/*.recitec` assets out of Git—rebuild
them from source in local `watch` sessions and CI.

<figure class="doc-diagram">
  <figcaption>Authoring loop</figcaption>
  <div class="doc-flow">
    <div class="doc-node">
      <strong>1. Write</strong>
      <span>.recite + IDs (LSP or Writer)</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-stamp">
      <strong>2. Check</strong>
      <span>schema · IDs · prose · PO</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-plate">
      <strong>3. Compile</strong>
      <span class="d-accent">recite watch → .recitec</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node">
      <strong>4. Test</strong>
      <span>trace · coverage · save impact</span>
    </div>
    <span class="doc-arrow" aria-hidden="true"></span>
    <div class="doc-node doc-node-box">
      <strong>5. Play</strong>
      <span>engine reload</span>
    </div>
  </div>
</figure>

## Source and schema

Use the [source format reference](/reference/source-format/) for syntax and keep existing `@` IDs
when revising prose. Whenever your game adds or changes a condition, effect, input, or metadata key,
update the schema producer, regenerate the manifest, and recompile against it.

## Edit, check, preview

- **Editors:** set up [your editor](/getting-started/editors/) or Writer for live diagnostics,
  completion, and guarded ID actions.
- **Headless verification:** start from the [complete CLI workflow](/examples/headless-cli/), then
  add fixtures and coverage checks from [testing dialogue](/guides/testing-dialogue/).
- **Prose and localisation:** check spelling and style with
  [prose checking](/guides/prose-checking/) and manage PO catalogues and voice handoffs with
  [localising dialogue](/guides/localisation/).
- **Teams:** see [working as a team](/guides/team-workflow/) for file layout and CI gates across
  writers, translators, and programmers.

## Watch and reload in-engine

Run `recite watch .` while editing so every save rebuilds `.recitec` without overwriting the last
working asset on error. Follow [edit and refresh dialogue](/adapters/authoring/) for engine reload
steps, and [patching a shipped game](/guides/patching-saves/) to check how dialogue edits affect
player saves.
