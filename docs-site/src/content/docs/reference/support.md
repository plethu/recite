---
title: Support and known limits
description: What stays stable before 1.0, how releases are tested, and what is still in progress.
---

Recite hasn't reached 1.0, but the scripts you write, and the IDs you rely on in them, keep working
across releases. A script that compiles with one release compiles with the next, or that release
ships an automated migration for it.

## What can still change

Compiled files (`.recitec`), saved sessions, the Rust and C APIs, and Writer's settings can change
between minor versions. They're still settling: the compiled format, for example, is changing so
large scenes load faster and use less memory ([#524](https://github.com/plethu/recite/issues/524)).
Fixing them now would mean carrying today's guesses past 1.0.

When one of them changes:

- compiled files are rebuilt from your scripts;
- a game refuses a compiled file or save version it doesn't support with a clear error rather than
  guessing, as [serialisation compatibility](/reference/serialization-compatibility/) describes;
- the [changelog](https://github.com/plethu/recite/blob/main/CHANGELOG.md) lists every API change
  and what to update.

## How releases are tested

Every release candidate runs the complete test suite before anything is published: the compiler and
runtime, the Bevy, Godot and Unity adapters, the editor integrations, and Writer. You can see
[each release candidate's run](https://github.com/plethu/recite/actions/workflows/release.yml) on
GitHub. Supported engine versions are listed with the [engine adapters](/adapters/).

## Known limits

- **Unreal adapter:** an adapter is planned ([#602](https://github.com/plethu/recite/issues/602));
  until then, Unreal games can use the [C API](/adapters/c/) directly.
- **Godot and Unity platforms:** releases carry libraries for Linux, macOS and Windows, but the
  adapters are tested in their engines only on Linux x86_64.
- **No shipped games yet:** Recite hasn't shipped in a commercial game. I'm writing one with it, the
  sprawling social-sim JRPG it started from.
- **Unsigned Writer downloads:** macOS and Windows warn on first launch until Writer's releases are
  signed ([#534](https://github.com/plethu/recite/issues/534)); the
  [install page](/getting-started/install/#writer) shows how to proceed.
- **Editor extension galleries:** the extensions aren't on the VS Code Marketplace, Open VSX
  (VSCodium, Cursor) or Zed's gallery yet ([#606](https://github.com/plethu/recite/issues/606));
  [editors](/getting-started/editors/) covers installing them directly.
- **Writer accessibility:** stories belong to everyone, so Writer is built for keyboard and
  screen-reader use and checked automatically on every change. It hasn't been hand-tested with every
  screen reader on every platform; if anything gets in your way, please report it and I'll fix it.
- **winget:** new versions wait for Microsoft's review and can arrive a few days after a release.

## Getting help

Ask questions, report bugs, and propose changes through the
[issue forms](https://github.com/plethu/recite/issues/new/choose). Report security problems
privately as the [security policy](https://github.com/plethu/recite/blob/main/SECURITY.md)
describes.
