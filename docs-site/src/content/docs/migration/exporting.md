---
title: Exporting a project
description: Export a Recite project to Ink, Twine or Yarn Spinner.
---

You can export a Recite project to [Ink](/migration/exporting-ink/),
[Twine](/migration/exporting-twee/) or [Yarn Spinner](/migration/exporting-yarn-spinner/). Your
translations come too, and Ink and Yarn Spinner keep your line IDs. Start with a preview:

```sh
recite export --format ink
```

Recite flags each line that will work differently or lose something. Add `--output` to write the
project to a new folder:

```sh
recite export --format ink --output harbour-ink
```

If anything will change, Recite asks first. `--accept-partial` skips the question.

Saves and recordings aren't exported.
