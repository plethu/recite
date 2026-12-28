# Patterns

## Calculations

Work the answer out in your game:

- `<<if $gold gt $price * 2>>` becomes a condition, such as `can_afford()`.
- `<<set $gold to $gold * 2>>` becomes an effect, such as `double_gold()`.
- `<<= $gold + 1>>` becomes a placeholder that your game fills in, such as `{next_gold}`.

Do the same for arrays and objects. `$bag.includes("key")` becomes a condition, such as
`has_item("key")`, and `<<run $bag.push("key")>>` becomes an effect, such as `give("key")`.

```recite
:: Shop default
:if can_afford()
  ! blocking double_gold()
  > speaker=Ada @total
    That makes {next_gold}.
-> END
```

## Random choices

Pick at random in your game, and use a condition for each result. `either("Rain.", "Sun.")` becomes:

```recite
:: Shop default
:if is_raining()
  > @rain
    Rain.
:else
  > @sun
    Sun.
-> END
```

## Links

A choice goes to a block, and a block's choices come after all its lines. If a link shows more text
on the same page, put that text in a new block:

```recite
:: Shop default
> speaker=Ada @fresh
  Fresh today.
  ? @look
    Look closer
    -> Shop_look
  ? @leave
    Leave
    -> END

:: Shop_look
> @rye
  It's rye.
-> END
```

If a link's condition uses a variable that changes later in the passage, move the rest of the
passage into a new block too. If a link's text depends on a condition, write one choice for each
version, with its condition in `requires=`.

## Links that depend on the story

Write a choice with a condition for each block the link can go to. For a link back to the last
passage, store which block the player came from in your game. Set it with an effect in each block
that leads there:

```recite
:: Weather default
> @noon
  Rain by noon.
  ? requires=(came_from("Shop")) @back_shop
    Back
    -> Shop
  ? requires=(came_from("Dock")) @back_dock
    Back
    -> Dock

:: Shop
! blocking set_came_from("Shop")
-> Weather

:: Dock
! blocking set_came_from("Dock")
-> Weather
```

## Included passages

Copy the passage's lines to where they're included. If the passage is long, jump to its block
instead. End that block with a jump to a new block for what comes next:

```recite
:: Shop default
> speaker=Ada @look
  Look at that sky.
-> Weather

:: Weather
> @noon
  Rain by noon.
-> Shop_2

:: Shop_2
> speaker=Ada @coat
  Take a coat.
-> END
```

## Sound and pictures

Use an effect, and do the rest in your game. `immediate` carries on at once, and `blocking` waits
for your game to finish:

```recite
:: Shop default
! immediate play_sound("bell")
! immediate show_picture("loaf")
! blocking wait(2)
> speaker=Ada @fresh
  Fresh today.
-> END
```

## Questions with typed answers

Ask the question in your game with an effect, and show the answer with a placeholder:

```recite
:: Shop default
! blocking ask_name()
> speaker=Ada @hello
  Hello, {name}.
-> END
```
