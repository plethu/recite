---
title: "Ink"
order: 1
---

- Game state stays in your game rather than split between engine code and
  [Ink](https://www.inklestudios.com/ink/) variables, so there's one place to save, debug and test
  it.
- Every line and choice has a built-in stable ID instead of relying on line text or hand-made tags.
  When you rewrite a line late in production, Recite marks its translations for review and its voice
  take as stale, and lists new lines that still need translating.
- Every condition and effect is checked against what your game provides, in your editor and in CI,
  catching broken references before anyone plays them.

See [Writing reactive RPG dialogue](/guides/reactive-rpg-dialogue/) for a scene that reads quest
state and remembers an answered question across saves.

Coming from Ink? You can [import your Ink project](/migration/ink/) straight into Recite with
`recite import` to keep working, or just to try it out.
