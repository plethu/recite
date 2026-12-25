### Once

Ask your game whether the lines have played. After they play, use an effect to tell it that they
have. The game has to save the answer:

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
