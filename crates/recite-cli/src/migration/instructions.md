# Finish the import

{count} couldn't be converted from {tool}. Each one is a `# TODO:` comment with the original
script. Until you convert them, the dialogue plays as if they weren't there.

For each one listed below:

1. Replace the comment with Recite that does the same thing. If there's an arrow under it, the
   dialogue goes there next: `# -> Shop_2`.
2. Don't change the text of any line or choice, or any `@` ID that's already there. Translations and
   saves use the IDs.
3. If a line has {a_tag}, use the tag as its ID, in lower case. If it starts with a digit, put `_`
   before it. `{tag}Loaf` becomes `@loaf`, and `{tag}0e3d` becomes `@_0e3d`.
4. If a line has no tag, or its ID is already taken, leave the ID out.
5. If you use a new condition, effect or placeholder, [add it to the schema](#add-to-the-schema).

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

## Add to the schema

If the project has a `schema.json`, add each new condition, effect and placeholder to it:

```json
{
  "inputs": {
    "next_gold": { "type": "int" }
  },
  "conditions": {
    "visited_market": { "params": [], "returns": "bool" }
  },
  "effects": {
    "set_visited_market": {
      "modes": ["blocking"],
      "params": [{ "name": "value", "type": "bool" }]
    }
  }
}
```

If the project has a `game` folder, run `recite schema bindings` too. Then handle conditions and
effects for a variable in the `DialogueState` file. Add a file to the handlers folder for each of
the others, like the ones that are already there.
