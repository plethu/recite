---
title: Exporting to Twine
description: Export a Recite project to a Twee file for Twine.
---

```sh
recite export --to twee --output harbour-twee
```

Import `harbour.twee` into Twine, or build it with Tweego. Each translation is its own story, such
as `harbour.fr.twee`.

This block:

```recite
:: quay default speaker=hale
> @morning
  Morning, {player_name}. Take this lantern.
! immediate give(lantern)
? requires=(has_item(boat_key)) @row_out
  Row out.
  -> END
? @wait
  Wait for the tide.
  -> END
```

becomes this passage:

```text
:: quay
hale: Morning, $player_name. Take this lantern.

<!-- give(lantern) -->
<!-- needs has_item(boat_key) -->
[[Row out.->END]]
[[Wait for the tide.->END]]
```

## What to finish in Twine

Twee is only text and links. Anything else depends on your story format:

- Conditions become comments, so every line and choice shows until you add your own checks.
- Effects become comments too.
- Placeholders become variables like `$player_name`. Set them in your story. SugarCube doesn't fill
  them in inside link text.
- Jumps become links labelled →. A passage can't end early, so split it where you need to.
- Plural lines always use the plural text.

Line and choice metadata is left out. Reimport generates new line and choice IDs and keeps the
passage links in order. When reimporting a Recite export with its schema, Recite can recover choice
conditions and immediate effect calls from the comments. A placeholder bound to a differently named
Recite input becomes a story variable named after the placeholder. Reimport each language's story as
a separate source.
