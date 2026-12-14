---
title: Support and known limits
description: What a 0.x release promises, what is tested where, and what isn't finished yet.
---

Recite hasn't reached 1.0 yet. Your scripts and IDs keep working across releases; compiled files,
saves and APIs can change between minor versions.

## What stays stable

Dialogue source and the `@` IDs you write in it keep working. A script that compiles with one
release compiles with the next, or that release ships an automated migration for it.

Before 1.0, these can change between minor versions (`0.3` to `0.4`):

- compiled assets (`.recitec`) and saved sessions;
- the Rust API and the C ABI;
- Writer and its settings.

A reader refuses a version it doesn't support instead of guessing, as
[serialization compatibility](/reference/serialization-compatibility/) describes. Recompile your
assets when upgrading, and check the
[changelog](https://github.com/plethu/recite/blob/main/CHANGELOG.md) for any migration notes.

## Which releases get fixes

Only the newest release series. Fixes ship as patch releases, such as `0.3.1`, when possible.

## What is tested where

| Component               | Targets built                                                                                                         | Automated testing                                                                             | Status                                  |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- | --------------------------------------- |
| **CLI &amp; LSP**       | Linux (x86-64, Arm64), macOS (Intel, Apple Silicon), Windows (x86-64)                                                 | Full suite on Linux; archive smoke on all targets; LSP session tests on Linux, macOS, Windows | Released (`0.3`)                        |
| **Editor integrations** | VS Code / VSCodium, Neovim, Zed, Helix                                                                                | Tested against real editor builds on Linux                                                    | Checkout install (marketplaces pending) |
| **Bevy adapter**        | Rust / Bevy 0.20 (0.20.1 or later)                                                                                    | Headless Bevy app conformance tests                                                           | Path dependency / crate                 |
| **Godot adapter**       | Godot `4.6.3`; GDExtension for Linux (x86-64, Arm64), macOS (Intel, Apple Silicon), Windows (x86-64)                  | Headless Godot 4.6.3 host tests on Linux x86-64 only                                          | Release asset (Asset Library pending)   |
| **Unity adapter**       | Unity `6.7+` (IL2CPP) &amp; `2022.3` (Mono); plugins for Linux x86-64, macOS (Intel, Apple Silicon), Windows (x86-64) | EditMode, PlayMode, and standalone player tests on Linux x86-64 only                          | Release asset (registry pending)        |
| **Writer**              | macOS, Windows, Linux (`.deb`, Nix)                                                                                   | Headless &amp; visual gallery checks                                                          | Preview (own version line)              |

## Known limits

- **No Unreal adapter:** Unreal games can call the C API directly until an adapter exists.
- **No shipped games yet:** Recite hasn't shipped in a commercial game.
- **Unsigned downloads:** macOS and Windows warn on first launch of Writer; the
  [install page](/getting-started/install/#writer) shows how to proceed.
- **Editor marketplaces:** VS Code Marketplace, Open VSX (VSCodium, Cursor), and the Zed extension
  gallery are not published yet; see [editors](/getting-started/editors/).
- **Writer accessibility:** Writer supports keyboard navigation and screen readers with automated
  checks, but hasn't been hand-tested with assistive technology on every platform. Please report
  anything that gets in your way.
- **Package manager lag:** New winget versions wait for Microsoft's review and can arrive a few days
  after a release.

## Getting help

Ask questions, report bugs, and propose changes through the
[issue forms](https://github.com/plethu/recite/issues/new/choose). Report security problems
privately as the [security policy](https://github.com/plethu/recite/blob/main/SECURITY.md)
describes.
