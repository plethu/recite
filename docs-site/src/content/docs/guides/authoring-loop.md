---
title: Authoring dialogue
description: Work from source edits through diagnostics, compilation and engine refresh.
---

Keep `.recite` source, schema declarations, PO catalogues and runtime fixtures in version control.
Compiled assets and generated schema manifests are outputs; edit the source they come from.

## Source and schema

Use the [source reference](/reference/source-format/) for syntax. Preserve stable IDs when editing
text. When the game API changes, update the schema producer, regenerate its manifest and compile
against it.

## Edit, check, preview

The [complete CLI example](/examples/headless-cli/) gives you a project to copy and commands from
validation through to traces. Use a configured
[text editor](https://github.com/plethu/recite/tree/main/editors) or Writer for diagnostics and
guarded ID actions; fix diagnostics before testing in the engine. See
[testing dialogue](/guides/testing-dialogue/) for fixture decisions and
[localisation](/guides/localisation/) for PO preview. [Working as a team](/guides/team-workflow/)
covers dividing a project between writers, translators and programmers.

## Watch and restart

The [engine authoring walkthrough](/adapters/authoring/) covers failed rebuilds and recovery,
accepted imports, and active versus next-session revisions.
[Patching a shipped game](/guides/patching-saves/) explains what happens to players' saves when the
dialogue changes. Game state stays with the host. Headless checks do not verify interactive editor
or native accessibility acceptance.
