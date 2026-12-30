---
title: Exporting to Yarn Spinner
description: What a Recite project becomes in Yarn Spinner, and what changes.
---

`recite export --to yarn` writes a Yarn Spinner 3 project. See
[exporting a project](/migration/exporting/) for how to run it.

## What you get

| Path               | What it holds                                                  |
| ------------------ | -------------------------------------------------------------- |
| `NAME.yarnproject` | The project file to open in Yarn Spinner.                      |
| `*.yarn`           | One file for each `.recite` file.                              |
| `Variables.yarn`   | A variable for each placeholder, if your dialogue has any.     |
| `NAME.ysls.json`   | The functions and commands your game needs to provide, if any. |
| `locales/*.csv`    | A string table for each language, if you have translations.    |
| `game/`            | Code for your game, when you add `--game unity`.               |

If you imported the project from Yarn Spinner, nodes and lines get their original names and IDs
back.

When you reimport a Recite export, pass the Yarn project so Recite can find its scripts and string
tables. Placeholders use the input's name on reimport, including in translations.

## In your game

Add `--game unity` to get a class for each effect and condition:

```sh
recite export --to yarn --game unity --output harbour-yarn
```

Copy the `game` folder into your project and fill in the classes in `Handlers`. The dialogue waits
for a blocking effect to finish:

```csharp
public sealed class FadeHandler : IBlockingEffectHandler<FadeEffect>
{
    private readonly Curtain curtain;

    public FadeHandler(Curtain curtain) => this.curtain = curtain;

    public async YarnTask Handle(FadeEffect effect) => await curtain.Close(effect.Seconds);
}
```

Bind them and set your placeholders before you start the dialogue:

```csharp
var handlers = new IDialogueHandler[] { new FadeHandler(curtain), new HasItemHandler(inventory) };
new DialogueBindings(handlers).Bind(dialogueRunner);
new DialogueValues { PlayerName = "Ada" }.ApplyTo(dialogueRunner.VariableStorage);
```

Call `ApplyTo` again when a placeholder changes.

If you use VContainer, register `DialogueBindings`, and each handler with
`AsImplementedInterfaces()`.

After another export, copy over `DialogueBindings.cs` and any new handlers.

## How it maps

| Recite                       | Yarn Spinner                                                         |
| ---------------------------- | -------------------------------------------------------------------- |
| Block                        | Node                                                                 |
| Line and choice IDs          | `#line:` tags                                                        |
| Speaker                      | `Name:` before the line, using the schema's display name             |
| Metadata                     | Hashtags on lines and options, headers on nodes                      |
| Condition                    | Function                                                             |
| Effect                       | Command                                                              |
| `:if`, `:match`, `requires=` | `<<if>>`                                                             |
| Placeholder                  | Variable, which your game sets                                       |
| Plural line                  | `[plural]` markup                                                    |
| Translation                  | String table row. Lines without a translation keep their source text |

## What changes

Written differently (`RECITE_EXPORT001`):

- Some names change, because Yarn Spinner doesn't allow `.` or `-` in names and keeps some for
  itself.
- A line break inside a line becomes a space.
- Deferred effects run when they're reached, instead of at the end of the dialogue.
- Tags and backslashes inside a plural line are dropped, and `%` becomes the count.
- Some languages use the same plural text for counts that had their own.
- If no choice in a group is available, the dialogue carries on after it.
- Yes-or-no placeholders show as `True` or `False`.
- In the text a condition gives its function, `"` becomes `'` and `\` is doubled.
- Whole numbers above 16,777,216 are rounded.

Left out (`RECITE_EXPORT002`):

- the reason a choice is unavailable
- `echo` on a choice, because Yarn Spinner sets this in the game
- metadata with spaces or symbols that a hashtag can't hold

Yarn Spinner also reads tags in the values your game gives a placeholder. If players can type a
name, put a backslash before any `[` or `]` in it.
