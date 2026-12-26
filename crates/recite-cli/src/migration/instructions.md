# Finish the import

{count} couldn't be converted from Yarn Spinner. Each one is a `# TODO:` comment with the original
script. Until you convert them, the dialogue plays as if they weren't there.

For each one listed below:

1. Replace the comment with Recite that does the same thing. If there's an arrow under it, the
   dialogue goes there next: `# -> Shop_2`.
2. Don't change the text of any line or choice, or any `@` ID that's already there. Translations and
   saves use the IDs.
3. If a line has a `#line:` tag, use the tag as its ID, in lower case. If it starts with a digit,
   put `_` before it. `#line:Loaf` becomes `@loaf`, and `#line:0e3d` becomes `@_0e3d`.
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

## Patterns

### Visited nodes

Replace `visited("Market")` with a condition. Before each way out of the `Market` block, add an
effect that records the visit:

```recite
:: Square default
:if visited_market()
  > speaker=Nadia @back
    Back from the market?
-> Market

:: Market
> speaker=Nadia @busy
  It's busy today.
! blocking set_visited_market(true)
-> END
```

### Once

Use a condition to check whether the lines have played, and an effect after them to record it. Save
the answer in your game:

```recite
:: Square default
:if (not met_nadia())
  > speaker=Nadia @first
    First time here?
  ! blocking set_met_nadia(true)
:else
  > speaker=Nadia @hello
    Hello again.
-> END
```

### Calculations

Work the answer out in your game:

- `<<if $gold > $price>>` becomes a condition, such as `can_afford()`.
- `<<set $gold = $gold * 2>>` becomes an effect, such as `double_gold()`.
- `{$gold + 1}` becomes a placeholder that your game fills in, such as `{next_gold}`.

```recite
:: Square default
:if can_afford()
  ! blocking double_gold()
  > speaker=Nadia @total
    That makes {next_gold}.
-> END
```

### Options

An option becomes a choice under the line before it. Its condition goes in `requires=`. The lines
under the option go in a new block, which ends with a jump to where the arrow points:

```recite
:: Square default
> speaker=Nadia @what
  What'll it be?
  ? requires=(visited_market()) @gossip
    Any gossip?
    -> Square_gossip
  ? @nothing
    Nothing.
    -> Square_2

:: Square_gossip
> speaker=Nadia @heard
  So I heard.
-> Square_2

:: Square_2
> speaker=Nadia @bye
  Mind the step.
-> END
```

### Line groups

Yarn Spinner plays one line of a group. Choose the line with a condition instead:

```recite
:: Square default
:if likes_rye()
  > speaker=Nadia @rye
    The rye's good.
:else
  > speaker=Nadia @bun
    Try a bun.
-> END
```

### When

The lines of each node are in the block that the arrow under its `when:` points to. Jump there when
its condition is met:

```recite
:: Nadia default
:if met_nadia()
  -> Nadia_2
:else
  -> Nadia_3

:: Nadia_2
> speaker=Nadia @friend
  There you are!
-> END

:: Nadia_3
> speaker=Nadia @stranger
  Can I help you?
-> END
```

### Detours

A jump in Recite doesn't return. Move what follows the `<<detour>>` into a new block, and end the
block that the detour goes to with a jump there:

```recite
:: Square default
> speaker=Nadia @look
  Look at that sky.
-> Weather

:: Weather
> speaker=Nadia @rain
  Rain by noon.
-> Square_2

:: Square_2
> speaker=Nadia @coat
  Take a coat.
-> END
```

If more than one block has a detour to the same place, copy its lines into each. Only one copy can
keep the original IDs, so leave them out of the others.

### Computed jumps

Write a jump to each place it can go, with a condition for each:

```recite
:: Square default
:if going_to_market()
  -> Market
:else
  -> Docks

:: Market
> speaker=Nadia @busy
  It's busy today.
-> END

:: Docks
> speaker=Nadia @quiet
  It's quiet today.
-> END
```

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
