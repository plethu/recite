---
title: Ink imports
description: Inspect Ink source and convert named knots, plain lines, diverts, and menu-only choices.
---

```sh
recite import story.ink --from ink
```

## Example input and output

```text title="camp.ink"
=== Start ===
Rain's let up, and the road south is finally dry enough for the cart.
+ [Pack the tent] -> Road
=== Road ===
Give me five minutes to hitch the mule, then we're off.
-> END
```

Menu-only `[Pack the tent]` choices become Recite choices without an echoed dialogue line; `-> END`
ends traversal.

## Supported vs. manual migration

| Supported by `recite import --from ink`                                                | Held back for manual migration                                                               |
| -------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Named knots (`=== Start ===`)                                                          | Top-level flow and declarations (not treated as a default knot)                              |
| Plain dialogue lines and `//` comments                                                 | Stitches, gathers, weave, glue, tunnels, threads                                             |
| Static `-> Target` diverts and `-> END`                                                | Variables, expressions, tags, external calls, includes                                       |
| Sticky menu-only choices (`+ [Label] -> Target`) following a line at the end of a knot | Once-only `*` choices (Recite does not inherit Ink's visit history) and output-mixed choices |

Any knot containing unsupported syntax is held back as a whole with source spans in the report so
dialogue isn't silently lifted out of flow control. Ink runtime JSON and Ink save files are not
import inputs.

Review every item as described in [importing a project](/migration/importer-boundaries/), and map
Ink variables/externals to Recite schema conditions and effects using the
[migration overview](/migration/). Syntax reference:
[Writing with ink](https://github.com/inkle/ink/blob/master/Documentation/WritingWithInk.md).
