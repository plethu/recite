# Patterns

## Sequences

Choose the text with a condition. For `{First time here?|Back again.}`, record that the line has
played with an effect, and save the answer in your game:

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

For a shuffle, such as `{~Rain.|Sun.}`, your game picks at random when it answers the condition.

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

Put a choice under the line before it, with its condition in `requires=`. What follows it goes in a
new block, which ends with a jump to where the arrow points:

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

If the choices are inside braces, put them with the choices after the braces, and add the condition
from the braces to each. If a choice's text changes with a condition, write one choice for each
text.

In Ink, a `*` choice can only be picked once. If the story can come back to it, add an effect at the
start of its block, such as `set_picked_gossip(true)`, and `not picked_gossip()` to its condition.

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

If more than one block has a tunnel to the same place, copy its lines into each. Only one copy can
keep the original IDs, so leave them out of the others.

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

If a thread is used in more than one place, only one copy can keep the original IDs, so leave them
out of the others.

## Knots with values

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
