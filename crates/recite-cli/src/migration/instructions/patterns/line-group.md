### Line groups

Yarn Spinner chooses one line of a group. Ask your game which one to play:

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
