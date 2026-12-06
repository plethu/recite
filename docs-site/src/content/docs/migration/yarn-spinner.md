---
title: Yarn Spinner imports
description: Inspect Yarn source and convert plain nodes, speakers, line IDs, and static jumps.
---

```sh
recite import story.yarn --from yarn
```

## Example input

```text title="bakery.yarn"
title: Counter
---
Nadia: Fresh rye loaves are out of the oven, if you don't mind burning your fingers. #line:rye_offer
<<jump Wrapping>>
===

title: Wrapping
---
Nadia: Wrapped in greaseproof paper. Don't drop it in the mud on your way home.
===
```

Node delimiters (`title:`, `---`, `===`) and body lines must start at column 1.

## Supported vs. manual migration

| Supported by `recite import --from yarn`                                                              | Held back for manual migration                                                     |
| ----------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Plain nodes (`title:`, `---`, `===`) and `//` comments                                                | Incomplete nodes, indented bodies, custom headers                                  |
| `Speaker: text` prefixes (including Unicode names such as `Élodie` that fit a bare Recite identifier) | Speaker names containing spaces, quotes, backslashes, brackets, or parentheses     |
| Trailing `#line:ID` tags (retained per [import ID rules](/migration/importer-boundaries/))            | General tags, expressions, saliency, detours, once/visit behaviour                 |
| Final static `<<jump Target>>`                                                                        | Options (`->`), conditional commands (`<<if>>`), and all other `<<command>>` calls |

When a node contains an unsupported command or branch, the importer holds back the entire node
rather than stripping a condition and importing its body unconditionally. Jumps to a held-back or
missing node fail native validation so nothing slips past review.

Yarn variable storage, presenters, localisation spreadsheets, and save files are not imported; see
[inspecting an import](/migration/importer-boundaries/) and the [migration overview](/migration/).
Syntax reference:
[Yarn Spinner lines and nodes](https://docs.yarnspinner.dev/2.2/getting-started/writing-in-yarn/lines-nodes-and-options).
