# Patterns

## Visited nodes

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

## Once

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

## Calculations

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

## Options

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

## Line groups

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

## When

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

## Detours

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

## Computed jumps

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
