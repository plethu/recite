---
title: Exporting a project
description: Export a Recite project to Ink, Twine, Yarn Spinner or JSON.
---

You can export a Recite project to [Ink](/migration/exporting-ink/),
[Twine](/migration/exporting-twee/) or [Yarn Spinner](/migration/exporting-yarn-spinner/).
Translations are included, and line IDs are the same in Ink and Yarn Spinner. For any other tool,
use [JSON](/migration/exporting-json/).

Start with a preview:

```sh
recite export --format ink
```

Recite flags each line that will work differently or lose something. Add `--output` to write the
project to a new folder:

```sh
recite export --format ink --output harbour-ink
```

If anything will change, Recite asks first. `--accept-partial` skips the question.

Add `--game` to get game code too. See [Ink](/migration/exporting-ink/#in-your-game) or
[Yarn Spinner](/migration/exporting-yarn-spinner/#in-your-game).

Saves and recordings aren't exported.
