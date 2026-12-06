---
title: Twee and Twine source imports
description: Inspect Twee passages and convert plain text with standalone static links.
---

```sh
recite import story.twee --from twee
```

## Example input

```text title="passages.twee"
:: Start
The station is quiet.
[[Listen->End]]
[[Leave|Exit]]

:: End
The signal returns.
```

## Supported vs. manual migration

| Supported by `recite import --from twee`                                                             | Held back for manual migration                                       |
| ---------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Plain passage headers (`:: Start`)                                                                   | `StoryData`, header tags/metadata, scripts, styles                   |
| Plain dialogue text                                                                                  | Story-format macros (SugarCube, Harlowe, etc.) and formatting markup |
| Final standalone link groups (``[[Target]]``, ``[[Label->Target]]``, ``[[Target<-Label]]``, `[[Label | Target]]`) following a line                                          | Inline links embedded inside prose, published Twine HTML exports |

Passages with unsupported syntax are held back as a whole with their source spans reported. The
first converted passage becomes the default block (`StoryData` does not select an entry passage
automatically), so confirm the intended entry block when reviewing the report via
[inspecting an import](/migration/importer-boundaries/). Syntax reference:
[Twee 3 specification](https://github.com/iftechfoundation/twine-specs/blob/master/twee-3-specification.md).
