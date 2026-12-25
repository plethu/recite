### Visited nodes

Replace `visited("Market")` with a condition. Before each way out of the `Market` block, add an
effect that tells your game about the visit:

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
