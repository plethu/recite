---
title: Exporting to Ink
description: Export a Recite project to Ink and hook it up to your game.
---

```sh
recite export --to ink --output harbour-ink
```

Open `main.ink` in Inky to play the story. Each translation is its own story, in
`locales/LANGUAGE/main.ink`.

This block:

```recite
:: quay default speaker=hale
> mood=gruff @morning
  Morning, {player_name}. Take this lantern.
! immediate give(lantern)
? requires=(has_item(boat_key)) @row_out
  Row out.
  -> END
? @wait
  Wait for the tide.
  -> END
```

becomes this knot:

```text
=== quay ===
Morning, {player_name}. Take this lantern. #id:morning #speaker:hale #mood:gruff
~ give("lantern")
+ {has_item("boat_key")} [Row out. #id:row_out]
  -> END
+ [Wait for the tide. #id:wait]
  -> END
```

## In your game

Add `--game unity` to get a class for each effect and condition:

```sh
recite export --to ink --game unity --output harbour-ink
```

Copy the `game` folder into your project and fill in the classes in `Handlers`:

```csharp
public sealed class GiveHandler : IEffectHandler<GiveEffect>
{
    private readonly Inventory inventory;

    public GiveHandler(Inventory inventory) => this.inventory = inventory;

    public void Handle(GiveEffect effect) => inventory.Add(effect.Item);
}
```

Bind them and set your placeholders before you start the story:

```csharp
var handlers = new IDialogueHandler[] { new GiveHandler(inventory), new HasItemHandler(inventory) };
new DialogueBindings(handlers).Bind(story);
new DialogueValues { PlayerName = "Ada" }.ApplyTo(story);
```

Call `ApplyTo` again when a placeholder changes.

If you use VContainer, register `DialogueBindings`, and each handler with
`AsImplementedInterfaces()`.

For inkjs, use `--game typescript` and fill in the functions in `handlers`:

```ts
bindDialogue(story, {
  effects: { ...giveHandler(inventory) },
  conditions: { ...hasItemHandler(inventory) },
});
setDialogueValues(story, { playerName: "Ada" });
```

After another export, copy over `DialogueBindings.cs` or `dialogue-bindings.ts` and any new
handlers.

Skip any empty lines you get from `Continue()`.

A knot's tags also turn up on the next line. Use `TagsForContentAtPath` to read only those.

## What's different in Ink

- Unavailable choices are hidden, and the player can't see why. If every choice is hidden, the story
  ends.
- Blocking effects don't pause the story, and deferred effects run straight away.
- Speakers have an ID but no display name.
- Choices with `echo=line(...)` don't play that line.
- Markup like `[slow]` is plain text.

Reimport with the main file and its includes to recover the variable declarations. Placeholders use
the input's name on reimport. Each translated story imports separately.
