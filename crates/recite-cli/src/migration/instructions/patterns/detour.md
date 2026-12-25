### Detours

Recite can't return to where a jump came from. Move what follows the `<<detour>>` into a block of
its own, and end the other block with a jump to it:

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
