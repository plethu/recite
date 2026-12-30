---
title: Godot
description: Install the Godot 4 addon and run dialogue through native Resources and Nodes.
---

Recite's Godot addon imports compiled `.recitec` files as `ReciteDialogueResource` and runs sessions
through `ReciteDialogueNode`. It's tested with Godot `4.6.3` on Linux x86_64, and the release addon
also carries libraries for Linux on Arm, macOS and Windows.

## Install

Download `recite-godot-addon-*.zip` from the
[latest release](https://github.com/plethu/recite/releases/latest). To build the addon from a Recite
checkout instead (`RECITE_GODOT_PROFILE=debug` for a debug build):

```sh
scripts/engines/package-godot-addon.sh
```

Extract the archive, copy `addons/recite` into your Godot project, and enable **Recite** under
**Project Settings → Plugins**. The archive also includes a playable `examples/basic-dialogue`
project.

## Run a scene

Add a `ReciteDialogueNode`, register effect and condition handlers, and start a block. The types
below are [written from your schema](#effects-and-conditions):

```gdscript title="dialogue_ui.gd"
extends Control

var recite: ReciteDialogueNode
var asset: ReciteDialogueResource
var items: Array[String] = []

func _ready() -> void:
	recite = ReciteDialogueNode.new()
	add_child(recite)
	recite.output.connect(_on_recite_output)
	recite.adapter_error.connect(_on_recite_error)
	recite.add_condition(DialogueCalls.HasItemCondition, _has_item)
	recite.add_effect(DialogueCalls.GiveItemEffect, _give_item)

	asset = ResourceLoader.load("res://dialogue/basic.recitec") as ReciteDialogueResource
	recite.start(asset, "start", "en-GB")

func _has_item(has: DialogueCalls.HasItemCondition) -> bool:
	return has.item in items

func _give_item(give: DialogueCalls.GiveItemEffect, ack: ReciteAck) -> void:
	items.append(give.item)
	ack.complete()

func _on_recite_output(output: ReciteOutput) -> void:
	var data := output.data()
	match output.kind():
		"line":
			print(data["line"]["text"])
		"prompt":
			for choice in data["choices"]:
				if choice["availability"]["is_available"]:
					recite.select_choice(choice["id"])
					break

func _on_recite_error(error: ReciteAdapterError) -> void:
	push_error(error.data())
```

### Effects and conditions

Recite writes a GDScript type for each effect and condition in your schema. Set the path in
`recite.project.toml` and commit the file. The file name sets the class name (`DialogueCalls` here):

```toml
[bindings.godot]
path = "scripts/dialogue_calls.gd"
```

**Project → Tools → Export Recite Schema**, `recite watch` and `recite schema bindings` update the
file. `recite project validate` fails when the file doesn't match the schema.

Dialogue calls the handlers above as `:if has_item("lamp")` and `! blocking give_item("lamp")`. A
blocking effect pauses the conversation until you call `ack.complete()`. To wait for an animation,
`await` it first. If you free the waiting node, the conversation stays paused.

When dialogue starts, the node logs an error for any effect or condition with no handler or
mismatched arguments. In tests, check that `recite.unhandled_calls(asset)` is empty. If an effect
can't be handled or its handler stops on an error, the node emits `effect_failed` and the
conversation continues.

Schema enums become GDScript enums and speakers become constants on `Speakers`. Registry IDs stay
strings. If a call takes two arguments of the same type,
[name them](/reference/source-format/#naming-arguments) in dialogue so reordering the schema can't
swap them.

An effect called `give_item` in your schema is `GiveItemEffect` in GDScript. You can choose a
different name with `code_name`:

```toml
[effects."渡す"]
code_name = "give"
modes = ["immediate"]
```

Writers use `渡す` in dialogue. Programmers use `GiveEffect` in GDScript.

`code_name` also works on enums, speakers, conditions and parameters. For the values of an enum, use
`value_code_names`:

```toml
[types."鍵"]
kind = "enum"
values = ["金", "銀"]
value_code_names = { "金" = "gold", "銀" = "silver" }
```

You can still match effects by name in `output` and use `register_condition`. Its callable returns a
`bool`, a `String` (for schema enums) or a `ReciteConditionFailure` with `message` set. Once you add
a typed effect, call `recite.leave_effect("name")` for each effect you still handle in `output`.

For saves, call `recite.snapshot()` and persist the bytes beside your game save. Restore with
`recite.restore(asset, bytes)` or `recite.restore_with_options(...)`, then check
`result.restore_outcome()` (`resumed` or `fallback`). See
[Patching a shipped game](/guides/patching-saves/).

### Reloading a running session

When you run the game from the Godot editor, `ReciteDialogueNode` checks for a rebuilt `.recitec`,
loads it, and continues the conversation from the same line. It then emits `reloaded` with the
current lines and choices. Use their IDs to replace the text on screen. If Recite can't find the
same spot in the new file, the conversation continues with the old text until you start it again.

## Localisation

Store translations in a `ReciteDialogueCatalogResource` (which survives Godot `.tres` save/load) and
attach it to `ReciteDialogueNode`:

```gdscript
var catalog := ReciteDialogueCatalogResource.new()
catalog.set_plural_forms("fr", "nplurals=2; plural=(n != 1);")
catalog.add_translation("fr", "shop_welcome", "Welcome back, {name}.", "Bon retour, {name}.", "formal")
catalog.add_plural_translation(
	"fr", "potion_stock", "One healing potion left.", "{count} healing potions left.",
	["Il reste une potion de soin.", "Il reste {count} potions de soin."], "formal"
)

$ReciteDialogueNode.set_locale_catalog(catalog)
$ReciteDialogueNode.start_with_variant(asset, "start", "fr-CA", "formal")
```

To load a gettext catalogue, pass the locale and the path to its UTF-8 PO source. A PO
`Plural-Forms` header can supply the rule for subsequent calls to `add_plural_translation`.

```gdscript
var catalog := ReciteDialogueCatalogResource.new()
var result := catalog.load_po_from_path("fr", "res://localisation/fr.po.txt")
if not result.is_ok():
	push_error(str(result.error()))
	return
$ReciteDialogueNode.set_locale_catalog(catalog)
```

If you already have a `PackedByteArray`, call `catalog.load_po_from_bytes("fr", "fr.po", po_bytes)`.
The source name is used in PO parse diagnostics.

For an exported game, the path loader needs the original PO bytes at the path you pass in. You can
keep the source as a raw file such as `fr.po.txt` and include it in your export preset's
[non-resource file filter](https://docs.godotengine.org/en/4.6/tutorials/export/exporting_projects.html#resource-options).
You can also load a file placed under `user://` at runtime, or import the PO into the catalogue
before export and save the catalogue as a `.tres` resource to include with your game.

On save restore, keep the catalogue assigned, supply any interpolation values again, and use
`restore_with_variant` when a grammatical variant is active.

## Export schema and refresh assets

Create a `ReciteSchemaDeclarations` Resource with a stable `producer_id`, point Project Settings
`recite/schema_resource` and `recite/schema_manifest` (and optionally `recite/cli_path`) at your
files, and run **Project → Tools → Export Recite Schema**. Failed exports keep the previous manifest
intact.

Godot keeps a derived `.lastgood` byte cache beside imported `.res` files inside `.godot/`; call
`node.asset_state(asset)` to compare active and available revision identities. See
[shared lifecycle rules](/adapters/#shared-lifecycle-rules) and the
[edit and refresh walkthrough](/adapters/authoring/).

## Upgrading

Close Godot, keep your authored `.recite`, `.recitec`, scene, schema, and catalogue files, and
replace the entire `addons/recite` folder with the new archive's copy (don't merge over an old copy,
or removed scripts will linger). Reopen Godot to load the new native library and reimport assets.
