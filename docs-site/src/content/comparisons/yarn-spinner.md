---
title: "Yarn Spinner"
order: 3
---

- Like [Yarn Spinner](https://docs.yarnspinner.dev/), Recite scripts can ask your game to do things.
  Instead of commands your game interprets while it runs, they use effects: typed requests declared
  in your game's schema. A misspelt effect or a wrong argument fails the check, not the playthrough.
- Game state lives in your game, read through questions your game answers, rather than in script
  variables, so there's one copy to save and test.

Coming from Yarn Spinner? You can [import your Yarn project](/migration/yarn-spinner/) straight into
Recite with `recite import` to keep working, or just to try it out.
