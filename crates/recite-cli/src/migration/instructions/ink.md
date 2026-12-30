# Patterns

## Sequences

Choose the text with a condition. For `{First time here?|Back again.}`, use an effect to record that
the line has played, and store that in your game:

```recite
:: quay default
:if met_ada()
  > speaker=ada @again
    Back again.
:else
  > speaker=ada @first
    First time here?
  ! blocking set_met_ada(true)
-> END
```

For a shuffle, such as `{~Rain.|Sun.}`, pick at random in your game when you check the condition.

## Calculations

Work the answer out in your game:

- `{gold > price * 2: …}` becomes a condition, such as `can_afford()`.
- `~ gold = gold * 2` becomes an effect, such as `double_gold()`.
- `{gold + 1}` becomes a placeholder that your game fills in, such as `{next_gold}`.

Do the same for `temp` variables and lists. `{mood ? angry: …}` becomes a condition, such as
`mood_is("angry")`, and `~ mood = calm` becomes an effect, such as `set_mood("calm")`.

```recite
:: quay default
:if can_afford()
  ! blocking double_gold()
  > speaker=ada @total
    That makes {next_gold}.
-> END
```

## Choices

Put a choice under the line before it, with its condition in `requires=`. Move what follows it into
a new block, and end that with a jump to where the arrow points:

```recite
:: quay default
> speaker=ada @what
  What'll it be?
  ? requires=(met_ada()) @gossip
    Any gossip?
    -> quay_gossip
  ? @nothing
    Nothing.
    -> quay_2

:: quay_gossip
> speaker=ada @heard
  So I heard.
-> quay_2

:: quay_2
> speaker=ada @bye
  Mind the step.
-> END
```

If the choices are inside braces, move them out to the choices after the braces, and add the
condition from the braces to each. If a choice's text depends on a condition, write one choice for
each version.

A `*` choice can only be picked once. If the story can come back to it, start its block with an
effect such as `set_picked_gossip(true)`, and add `not picked_gossip()` to its condition.

When a condition fails, Ink hides the choice and Recite shows its text as a locked option. To keep
the text hidden, use `:if` to show a prompt that omits the choice. Keep each choice ID on one
definition. See the [visit history example proposal](https://github.com/plethu/recite/issues/699)
for tracking topics in game state.

## Tunnels

A jump in Recite doesn't return. Move what follows the tunnel into a new block, and end the block
that the tunnel goes to with a jump there:

```recite
:: quay default
> speaker=ada @look
  Look at that sky.
-> weather

:: weather
> speaker=ada @rain
  Rain by noon.
-> quay_2

:: quay_2
> speaker=ada @coat
  Take a coat.
-> END
```

If more than one block has a tunnel to the same place, copy its lines into each. Keep the original
IDs in one copy, and leave them out of the others.

## Threads

Copy the thread's lines and choices to where it's used:

```recite
:: quay default
> speaker=ada @ask
  What now?
  ? @look
    Look around.
    -> END
  ? @buy
    Buy a loaf.
    -> END
```

If a thread is used in more than one place, keep the original IDs in one copy, and leave them out of
the others.

## Knots with parameters

Set the value with an effect before the jump, and use a placeholder or a condition where the knot
uses it. `-> buy(3)` becomes:

```recite
:: quay default
! blocking set_count(3)
-> buy

:: buy
> speaker=ada @loaves
  {count} loaves.
-> END
```

## Computed jumps

Write a jump to each place it can go, with a condition for each:

```recite
:: quay default
:if going_to_market()
  -> market
:else
  -> docks

:: market
> speaker=ada @busy
  It's busy today.
-> END

:: docks
> speaker=ada @quiet
  It's quiet today.
-> END
```
