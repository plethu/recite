---
title: Exporting to Ink
description: Export a Recite project to Ink and hook it up to your game.
---

```sh
recite export --format ink --output harbour-ink
```

Open `main.ink` in Inky to play the story. Each translation is its own story, in
`locales/LANGUAGE/main.ink`.

This block:

```recite
:: quay default speaker=hale
> mood=gruff @morning
  Morning, {player_name}. Take this lantern.
! immediate give(lantern)
? requires=(has_item(boat_key)) @row_out
  Row out.
  -> END
? @wait
  Wait for the tide.
  -> END
```

becomes this knot:

```text
=== quay ===
Morning, {player_name}. Take this lantern. #id:morning #speaker:hale #mood:gruff
~ give("lantern")
+ {has_item("boat_key")} [Row out. #id:row_out]
  -> END
+ [Wait for the tide. #id:wait]
  -> END
```

## In your game

Set your placeholders, and bind your effects and conditions:

```csharp
story.variablesState["player_name"] = "Ada";
story.BindExternalFunction("give", (string item) => inventory.Add(item));
story.BindExternalFunction("has_item", (string item) => inventory.Has(item));
```

Leave `lookaheadSafe` off, or effects can run twice. Skip any empty lines you get from `Continue()`.

A knot's tags also turn up on the next line. Use `TagsForContentAtPath` to read only those.

## What's different in Ink

- Unavailable choices are hidden, and the player can't see why. If every choice is hidden, the story
  ends.
- Blocking effects don't pause the story, and deferred effects run straight away.
- Speakers have an ID but no display name.
- Choices with `echo=line(...)` don't play that line.
- Markup like `[slow]` is plain text.
