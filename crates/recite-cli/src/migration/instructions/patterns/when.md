### When

Yarn Spinner uses `when:` to choose between nodes with the same title. Choose between their blocks
with a condition instead:

```recite
:: Square default
:if met_nadia()
  -> Friends
:else
  -> Strangers

:: Friends
> speaker=Nadia @friend
  There you are!
-> END

:: Strangers
> speaker=Nadia @stranger
  Can I help you?
-> END
```
