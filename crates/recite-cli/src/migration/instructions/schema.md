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

If the project has a `game` folder, run `recite schema bindings` too. Then handle the new conditions
and effects in the `DialogueState` file, next to the ones that are already there.
