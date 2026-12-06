---
title: Support and known limits
description: What a 0.x release promises, what is tested where, and what isn't finished yet.
---

Recite is at 0.2: early, used in real projects, and still changing. This page says what you can rely
on, how it's tested, and where the rough edges are.

## What stays stable

Dialogue source and the IDs you write in it keep working. A script that compiles with one release
compiles with the next, or that release ships an automated migration for it.

Before 1.0, these can change between minor versions (0.2 to 0.3):

- compiled assets (`.recitec`) and saved sessions;
- the Rust API and the C ABI;
- Writer, and its settings.

A reader refuses a version it doesn't support instead of guessing, as
[serialization compatibility](/reference/serialization-compatibility/) describes. Recompile your
assets with the release you upgrade to. The
[changelog](https://github.com/plethu/recite/blob/main/CHANGELOG.md) lists each change and what to
do about it.

## Which releases get fixes

Only the newest release series. A fix ships as a patch release, such as 0.2.1, when it can.

## What is tested where

- **CLI and language server:** built for Linux (x86-64 and Arm64), macOS (Intel and Apple silicon)
  and Windows (x86-64). Every release's archives are unpacked and run on each of those targets
  before publication. The full test suite runs on Linux, and the language server's editing-session
  tests also run on Windows and macOS.
- **Editors:** the ready-made editor integrations are tested against real editor builds on Linux;
  other editors use the same language server.
- **Engines:** the Godot 4.6 adapter is tested in a headless Godot on Linux, and the Bevy 0.20
  companion in headless Bevy apps. The Unity package targets Unity 6.7 and later, and currently
  bundles its native plugin for Linux x86-64 only.
- **Writer:** builds for all three desktop platforms. It is a preview with its own version number.

## Known limits

- **Unsigned downloads.** macOS and Windows warn before the first launch of Writer, and the
  [install page](/getting-started/install/#writer) shows how to proceed.
- **Writer accessibility.** Writer supports the keyboard and screen readers, with automated checks,
  but hasn't been tested by hand with assistive technology on every platform. Please report anything
  that gets in your way.
- **Package managers.** New winget versions wait for Microsoft's review, so they can arrive a few
  days after a release.

Some things Recite leaves to your game on purpose. Game state lives in the game, and a script's
effects are typed requests that your code decides whether to carry out. Scripts can't run arbitrary
code.

## Getting help

Ask questions, report bugs and propose changes through the
[issue forms](https://github.com/plethu/recite/issues/new/choose). Report security problems
privately, as the [security policy](https://github.com/plethu/recite/blob/main/SECURITY.md)
describes.
