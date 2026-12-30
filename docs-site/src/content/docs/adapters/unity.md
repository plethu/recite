---
title: Unity
description: Install and use the Unity GameObject adapter.
---

Recite's Unity Package Manager package targets Unity `6.7+` (`6000.7.0b2` tested with IL2CPP, plus
an experimental CoreCLR player check) with best-effort compatibility on Unity `2022.3`
(`2022.3.62f3` tested with Mono). The release package carries native plugins for Linux x86_64, macOS
and Windows, and is tested on Linux. It has no Entities dependency.

## Install

Download `com.recite.dialogue-*.tgz` from the
[latest release](https://github.com/plethu/recite/releases/latest) and add it with Unity Package
Manager's **Add package from tarball**. To build it from a Recite checkout instead, with a plugin
for Linux only:

```sh
CARGO_TARGET_DIR=/path/on/disk/recite-target scripts/engines/unity/build-upm.sh
```

The script writes `com.recite.dialogue-VERSION-linux-x86_64.tgz`, including the **Basic Dialogue**
sample.

## Run a scene

Put a `ReciteDialogueRunner` on a GameObject and register handlers for its effects and conditions.
The types below are [written from your schema](#effects-and-conditions):

```csharp title="DialogueDriver.cs"
using System.Collections.Generic;
using Game.Dialogue;
using Recite.Unity;
using Recite.Unity.GameObjects;
using UnityEngine;

public sealed class DialogueDriver : MonoBehaviour
{
    [SerializeField] private ReciteDialogueRunner runner;
    private readonly HashSet<string> items = new HashSet<string>();

    private void Start()
    {
        runner.AddCondition((HasItemCondition has) => items.Contains(has.Item));
        runner.AddEffect((GiveItemEffect give, ReciteAck ack) =>
        {
            items.Add(give.Item);
            ack.Complete();
        });
        runner.StartDialogue();
    }

    // Connect this to the runner's Line event.
    public void OnReciteLine(ReciteLine line) => Debug.Log(line.Text);

    public void Choose(string choiceId) => runner.SelectChoice(choiceId);
}
```

### Dialogue events

Existing **Output** and **Error** Inspector bindings still work. To migrate a listener that
downcasts **Output**, bind it to the event for the payload it needs:

| Runner event        | Payload                                               |
| ------------------- | ----------------------------------------------------- |
| **Line**            | `ReciteLine`                                          |
| **Prompt**          | `RecitePromptOutput` with choices and any prompt line |
| **Effect**          | `ReciteEffect`                                        |
| **Ending**          | `ReciteEndOutput` with any deferred effects           |
| **Error**           | `ReciteAdapterException`                              |
| **Resume Fallback** | `ReciteResumeFallback`                                |

Use **Output** to receive every gameplay output in order. For a runner call, each item reaches
**Output**, then its typed Inspector event, then the matching C# event on `runner.Service`, and
finally any registered effect handlers. Read a prompt's embedded line from **Prompt** and deferred
effects from **Ending**. Traversal errors and resume fallbacks reach the runner before the service.
Asset setup and Editor reload errors use the runner's **Error** event. Direct service operations use
the service events even when called from a runner listener.

Calls made in a listener evaluate conditions inline and queue their notifications behind the current
delivery. A restart inside **Ending** can therefore evaluate conditions before the previous ending's
deferred effect handlers update game state. To have those changes available to the new dialogue's
conditions, wait until the ending delivery finishes before restarting.

### Effects and conditions

Recite writes a C# type for each effect and condition in your schema. Set the path and namespace in
`recite.project.toml` and commit the file:

```toml
[bindings.unity]
path = "Assets/Scripts/DialogueCalls.cs"
namespace = "Game.Dialogue"
```

**Tools &gt; Recite &gt; Export Schema**, `recite watch` and `recite schema bindings` update the
file. `recite project validate` fails when the file doesn't match the schema.

Dialogue calls the handlers above as `:if has_item("lamp")` and `! blocking give_item("lamp")`. A
blocking effect pauses the conversation until you call `ack.Complete()`. To wait for an animation,
keep `ack` until it ends.

When dialogue starts, the runner logs an error for any effect or condition with no handler or
mismatched arguments. In tests, check that `runner.UnhandledCalls(asset)` is empty. If an effect
can't be handled, the runner raises **Effect Failed** and the conversation continues.

Schema enums become C# enums and speakers become constants on `Speakers`. Registry IDs stay strings.
If a call takes two arguments of the same type,
[name them](/reference/source-format/#naming-arguments) in dialogue so reordering the schema can't
swap them.

An effect called `give_item` in your schema is `GiveItemEffect` in C#. You can choose a different
name with `code_name`:

```toml
[effects."渡す"]
code_name = "give"
modes = ["immediate"]
```

Writers use `渡す` in dialogue. Programmers use `GiveEffect` in C#.

`code_name` also works on enums, speakers, conditions and parameters. For the values of an enum, use
`value_code_names`:

```toml
[types."鍵"]
kind = "enum"
values = ["金", "銀"]
value_code_names = { "金" = "gold", "銀" = "silver" }
```

If you use schema registrations, fill in **Code Name** instead.

You can handle effects by name in **Effect**, **Ending** or **Output**, and register conditions by
name on `runner.Service`. Once you add a typed effect handler, call `runner.LeaveEffect("name")` for
each effect you still handle in an event listener.

For plain C# code without a MonoBehaviour, drive `ReciteDialogueService` directly (all calls and
`Dispose` must stay on the owner thread):

```csharp
using var service = new ReciteDialogueService();
service.AddCondition((HasItemCondition has) => inventory.Has(has.Item));
service.SetInterpolationValues(new[] { ReciteInterpolationValue.String("name", "Ada") });
service.SetPoCatalog(new[] { new RecitePoDocument("fr", File.ReadAllBytes("fr.po")) });

var first = service.Start(compiledAsset.ToDialogueAsset(), locale: "fr-CA");
```

Save sessions with `Snapshot()` and resume against the current asset using
`ReciteDialogueRunner.Restore` (configured with **Max Resume Level** and **Resume Fallback**) or
`ReciteDialogueService.Resume`. See [Patching a shipped game](/guides/patching-saves/).

### Reloading a running session

In Play Mode, when Unity reimports a `.recitec`, `ReciteDialogueRunner` loads it and continues the
conversation from the same line. It then raises `Reloaded` with the current lines and choices. Use
their IDs to replace the text on screen. If Recite can't find the same spot in the new file, the
conversation continues with the old text until you start it again. If you use
`ReciteDialogueService` directly, call its `Reload`.

## Localisation

Pass PO bytes via `SetPoCatalog` before `Start`. Recite validates gettext plural rules, entries, and
placeholders; a failed catalogue update leaves the previous catalogue active, and missing
translations fall back to authored source text. Call `SetLocaleVariant` when using grammatical
variants.

## Export schema and refresh assets

Create a `ReciteSchemaRegistration` asset, set its output path (`Assets/*.json`), and run **Tools
&gt; Recite &gt; Export Schema**. The editor passes the asset's stable GUID to `recite schema
export` and keeps the previous manifest if validation fails.

Unity's `ScriptedImporter` validates `.recitec` imports and caches the last valid copy under
`Library/Recite/CompiledCache/<asset GUID>.recitec` (deleting `Library` clears this derived cache).
See [shared lifecycle rules](/adapters/#shared-lifecycle-rules) and the
[edit and refresh walkthrough](/adapters/authoring/).

## Upgrading legacy scenes

Older scenes that referenced `.recitec` files as a Unity `TextAsset` (including fresh imports of the
**Basic Dialogue** sample before first rebind) need their scene references updated to
`ReciteCompiledAsset`. Keep the original `.recitec.meta` GUID and run **Tools &gt; Recite &gt;
Migrate Legacy Compiled Asset References**. Original scene and prefab YAML is backed up under
`Library/Recite/MigrationBackups`.
