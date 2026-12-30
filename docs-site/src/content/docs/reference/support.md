---
title: Support and known limits
description: Compatibility policy, conditions for stability, release testing, and known limits.
---

Recite hasn't reached 1.0, but the scripts you write, and the IDs you rely on in them, keep working
across releases. A script that compiles with one release compiles with the next, or that release
ships an automated migration for it.

## What can still change

Compiled files (`.recitec`), saved sessions, the Rust and C APIs, and Writer's settings can change
between minor versions until Recite declares each one stable. Rebuild compiled files from your
scripts when upgrading. Readers reject unsupported compiled files and saves with an error. See
[serialisation compatibility](/reference/serialization-compatibility/) for format versions and the
[changelog](https://github.com/plethu/recite/blob/main/CHANGELOG.md) for API changes and upgrade
steps.

## Conditions for stability

Each can become stable separately. The commitments below start when Recite declares that part
stable. There is no deadline tied to 1.0.

### Compiled files

The [new layout](https://github.com/plethu/recite/issues/524) must ship, with
[pools](https://github.com/plethu/recite/issues/603) either included or ruled out. After that, two
consecutive released minor versions must use the same compiled format. Once stable, the upgrade path
is still to rebuild `.recitec` files from source with the matching compiler.

### Saved sessions

A running game must load its players' saves through
[real patches](https://github.com/plethu/recite/issues/700). The save format must then stay the same
for two consecutive minor releases. Once stable, Recite will read or migrate older saves within each
major version of the save format and document how to convert them between major versions.

### C ABI

Unity and [Unreal](https://github.com/plethu/recite/issues/602) must both run on the C ABI without
requiring a breaking change. Once stable, incompatible changes require a new ABI major.

### Rust API

The planned 0.4.0 removals must be complete. Bevy and at least one other Rust host must then use the
API through a release without requiring a breaking change. Once stable, incompatible changes require
a new Rust API major.

### Deprecation in both APIs

Once an API is stable, a deprecated feature keeps working for at least one full intervening minor
release. It can only be removed in a later breaking major release.

### Writer settings

Writer's settings remain provisional until upgrade tests cover a released settings change. Once
stable, Writer will migrate settings within each major version of the settings format.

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
