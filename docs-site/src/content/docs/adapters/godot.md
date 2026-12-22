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

Load a compiled `.recitec` as a `ReciteDialogueResource`, connect `output` and `adapter_error` on a
`ReciteDialogueNode`, and start a block:

```gdscript title="dialogue_ui.gd"
extends Control

var recite: ReciteDialogueNode
var asset: ReciteDialogueResource

func _ready() -> void:
	recite = ReciteDialogueNode.new()
	add_child(recite)
	recite.output.connect(_on_recite_output)
	recite.adapter_error.connect(_on_recite_error)

	asset = ResourceLoader.load("res://dialogue/basic.recitec") as ReciteDialogueResource
	var started := recite.start(asset, "start", "en-GB")
	if not started.is_ok():
		push_error(started.error())

func _on_recite_output(output: ReciteOutput) -> void:
	var data := output.data()
	match data.get("kind", ""):
		"line":
			print(data["line"]["text"])
		"prompt":
			for choice in data["choices"]:
				if choice["availability"]["is_available"]:
					recite.select_choice(choice["id"])
					break
		"effect":
			var effect: Dictionary = data["effect"]
			if effect["mode"] == "blocking":
				recite.acknowledge_effect(effect["id"], true, "")
		"end":
			for effect in data["deferred_effects"]:
				print("deferred: %s" % effect["function"])

func _on_recite_error(error: ReciteAdapterError) -> void:
	push_error(error.data())
```

Condition callables return a `bool`, a `String` (for schema enums), or a `ReciteConditionFailure`
with its `message` set.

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
