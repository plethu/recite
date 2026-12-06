<picture>
  <source
    media="(prefers-color-scheme: dark)"
    srcset="assets/identity/recite-wordmark-reversed.svg"
  >
  <img src="assets/identity/recite-wordmark.svg" alt="Recite" width="260">
</picture>

[![CI](https://github.com/plethu/recite/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/plethu/recite/actions/workflows/ci.yml)
[![MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-683e62?style=flat-square&labelColor=241f27)](LICENSE)

> Words are events, they do things, change things.
>
> — Ursula K. Le Guin, "Telling Is Listening," *The Wave in the Mind* (2004)

Recite is testable, reviewable, and pleasant tooling for authoring interactive narratives. It's the
tool I've always wished I had when working on dialogue-heavy games.

![The same Relay Hub scene in Neovim with Recite LSP (left) and Writer's branching graph (right), showing its greeting and four branches.](docs/assets/recite-scene.png)

[Open image](docs/assets/recite-scene.png)

I want the tooling to hold up as a story gets ambitious: scenes you can review and
[test](https://recite.plethu.co.uk/guides/testing-dialogue/),
[localisation IDs](https://recite.plethu.co.uk/guides/localisation/) that survive nearby edits, and
validation before you open the game.

Scripts make
[typed, schema-checked requests](https://recite.plethu.co.uk/reference/source-format/#conditions-and-effects)
to your game rather than changing its state themselves.

Use [Writer](apps/writer/README.md), or the
[compiler](https://recite.plethu.co.uk/getting-started/install/) and LSP with
[VS Code](editors/vscode/README.md), [Neovim](editors/recite-neovim/README.md) or
[Zed](editors/zed/README.md). Engine integrations: [Bevy](crates/recite-bevy/README.md) ·
[Godot](addons/recite/README.md) · [Unity](Packages/com.recite.dialogue/README.md).

This is an early release, 0.2. Scripts you write and their IDs will keep working from one release to
the next, or come with a migration. Compiled files, saves and the APIs can still change before 1.0,
and Writer is earlier along than the rest. The
[support notes](https://recite.plethu.co.uk/reference/support/) say what's covered and what isn't
yet.

[Install it](https://recite.plethu.co.uk/getting-started/install/), then start a project:

```sh
recite new my-story
cd my-story
recite play
```

The [documentation](https://recite.plethu.co.uk/) walks on from there.

I'd love to hear how you get on with it. Questions, rough edges and ideas are all welcome as
[issues](https://github.com/plethu/recite/issues/new/choose), and code contributions are open, with
an issue first; [CONTRIBUTING.md](CONTRIBUTING.md) explains how.
