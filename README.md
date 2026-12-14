<picture>
  <source
    media="(prefers-color-scheme: dark)"
    srcset="assets/identity/recite-wordmark-reversed.svg"
  >
  <img src="assets/identity/recite-wordmark.svg" alt="Recite" width="260">
</picture>

[![CI](https://github.com/plethu/recite/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/plethu/recite/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/plethu/recite?style=flat-square&label=release&color=683e62&labelColor=241f27)](https://github.com/plethu/recite/releases/latest)
[![MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-683e62?style=flat-square&labelColor=241f27)](LICENSE)

> Words are events, they do things, change things.
>
> — Ursula K. Le Guin, "Telling Is Listening," *The Wave in the Mind* (2004)

Recite is a dialogue language and set of tools for games. It's what I've always wished I had when
making dialogue-heavy games: something I could trust as a story got ambitious, that was pleasant to
use, and that worked in whatever editor and engine I was already using.

![The same Relay Hub scene in Neovim with Recite LSP (left) and Writer's branching graph (right), showing its greeting and four branches.](docs/assets/recite-scene.png)

Scenes are plain text. A script asks your game questions and makes typed requests of it; your game
decides what happens, so a script never reaches into game state. Because of that, CI can check every
scene without opening the engine and catch jumps to blocks that don't exist, effects your game's
schema doesn't define, missing translations and edits that would break a save. Every line and choice
keeps an `@` ID separate from its wording, so translations, voice takes and saves survive rewrites.

You can work in Writer, Recite's desktop app, or in your own editor through the language server.
Writer lets you add beats, lines and replies, and follow how a scene branches without touching the
source. Every release checks that Writer stays responsive on a 50,000-line project. If you work with
coding agents, the CLI gives them structured output, stable diagnostic codes and runs that repeat
exactly, so they check their work the same way CI does.

Scenes run in Bevy, Godot and Unity, or from Rust or C. If your dialogue is already in Ink, Yarn
Spinner, Twee, JSON or CSV, `recite import` turns it into a Recite project.
[Choosing dialogue tools](https://recite.plethu.co.uk/guides/alternatives/) compares Recite with
Ink, articy:draft, Yarn Spinner and others.

Recite hasn't reached 1.0 yet. Scripts you write and their IDs keep working from one release to the
next, or the release includes a migration. Compiled files, saves and APIs can still change between
minor versions, and Writer is a preview that's versioned separately. The
[support notes](https://recite.plethu.co.uk/reference/support/) say what's tested where and what
isn't finished.

## Try it

[Install Recite](https://recite.plethu.co.uk/getting-started/install/), then start a project:

```sh
recite new my-story
cd my-story
recite play
```

The [documentation](https://recite.plethu.co.uk/) carries on from there, including editor and engine
setup.

I'd love to hear how you get on with it. Questions, rough edges and ideas are all welcome as
[issues](https://github.com/plethu/recite/issues/new/choose). Code contributions are open too,
starting from an issue; [CONTRIBUTING.md](CONTRIBUTING.md) explains how.
