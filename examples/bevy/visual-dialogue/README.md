# Recite Bevy visual dialogue

A dialogue box drawn with `bevy_ui`, showing the speaker by their schema display name, the line and
numbered choices from the bundled `assets/lighthouse.recite`. Run it from the repository root:

```sh
cargo run --manifest-path examples/bevy/visual-dialogue/Cargo.toml
```

Space or Enter shows the next line, a number key picks a choice, and R starts again at the end.

The example is its own Cargo workspace, so builds and checks in the main workspace do not compile
Bevy's renderer; the example's first build does. It compiles the scene on startup, so there is no
build step. A game instead uses Bevy's asset server to load the `.recitec` files written by `recite
compile`.

Two things a game has to do that the headless example hides:

- Start the session only after `ReciteAssetStatus` reports the scene as accepted, which happens a
  frame after the asset is added.
- Send `ReciteRequest::End` before starting again; a session stays open after its last line.
