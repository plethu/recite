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

Recite is a dialogue language and set of tools for games. It's what I always wished I had when
working on dialogue-heavy games: something I could trust with a big story, and a convivial tool that
fits whatever editor, engine and way of working I already had.

![The same Relay Hub scene in Neovim with Recite LSP (left) and Writer's branching graph (right), showing its greeting and four branches.](docs/assets/recite-scene.png)

Your game keeps its own state. Scripts ask it questions and make typed requests, and Recite checks
them against your game's schema before the game runs. Every line has a stable ID, so translations,
voice takes and saves survive rewrites.

You can write in Writer, Recite's desktop app, without touching the source, or in VS Code, Neovim,
Zed or Helix through the language server. Scenes run in Bevy, Godot and Unity, or from Rust or C.
Recite was designed with coding agents in mind as well, so the CLI prints structured JSON,
diagnostics have stable codes, and the same run always gives the same result.

I've spent a lot of time on how each of these, from the CLI to Writer to the engine adapters, feels
to use. Recite is fast and heavily tested. Every release candidate opens a 50,000-line project in
Writer and fails if opening, searching or typing gets slow.

`recite import` brings in Ink, Yarn Spinner, Twee, JSON and CSV. `recite export` is planned, so you
can take your work back out with its line IDs intact if Recite stops suiting you.
[Choosing dialogue tools](https://recite.plethu.co.uk/guides/alternatives/) compares Recite with
other options.

Recite hasn't reached 1.0 yet. Your scripts and IDs keep working across releases, though compiled
files, saves and APIs can still change. The
[support notes](https://recite.plethu.co.uk/reference/support/) have the details.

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
