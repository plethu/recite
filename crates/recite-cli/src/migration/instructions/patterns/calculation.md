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
