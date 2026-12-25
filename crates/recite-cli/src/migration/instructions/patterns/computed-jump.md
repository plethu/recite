### Computed jumps

List each place the jump can go, with a condition for each:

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
