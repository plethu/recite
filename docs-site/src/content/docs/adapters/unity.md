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

Use `ReciteDialogueRunner` on a GameObject for UnityEvent-driven scenes. Register condition
callbacks in `Start` (or later, after the runner's `Awake` creates its service):

```csharp title="DialogueDriver.cs"
using Recite.Unity;
using Recite.Unity.GameObjects;
using UnityEngine;

public sealed class DialogueDriver : MonoBehaviour
{
    [SerializeField] private ReciteDialogueRunner runner;
    private bool hasCellarKey;

    private void Start()
    {
        runner.Service.RegisterCondition("has_key", _ => hasCellarKey);
        runner.StartDialogue();
    }

    public void OnReciteOutput(ReciteOutput output)
    {
        if (output is ReciteEffectOutput effectOutput
            && effectOutput.Effect.Mode == "blocking"
            && effectOutput.Effect.Function == "grant_item")
        {
            hasCellarKey = true;
            runner.AcknowledgeEffect(effectOutput.Effect.Id);
        }
    }

    public void Choose(string choiceId) => runner.SelectChoice(choiceId);
}
```

For plain C# code without a MonoBehaviour, drive `ReciteDialogueService` directly (all calls and
`Dispose` must stay on the owner thread):

```csharp
using var service = new ReciteDialogueService();
service.RegisterCondition("has_key", args => inventory.Has((string)args[0]));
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
