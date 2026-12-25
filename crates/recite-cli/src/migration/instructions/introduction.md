# Finish the import

{count} couldn't be converted from Yarn Spinner. Each one is a `# TODO:` comment with the original
script. You can play the dialogue before you finish. It skips the comments.

For each one listed below:

1. Replace the comment with Recite that does the same thing.
2. Don't change the text of any line or choice, or any `@` ID that's already there. Translations and
   saves use the IDs.
3. If a line has a `#line:` tag, use the tag as its ID. `#line:loaf` becomes `@loaf`. Otherwise,
   leave the ID out.
4. If you use a new condition, effect or placeholder, [add it to the schema](#add-to-the-schema).

Then run these in this folder:

```sh
recite id assign
recite compile src --output build/main.recitec
recite project validate
{check}
```

The last command lists each line that's missing or has changed. When it finds none, delete this
file.

## What's left
