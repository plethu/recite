extends RefCounted

const ASSET := "res://dialogue/multilingual_scene.recitec"


static func run(host: Node) -> Array[String]:
	var asset := load(ASSET) as ReciteDialogueResource
	if asset == null:
		return ["The multilingual scene should import as a ReciteDialogueResource"]
	var player := ReciteDialogueNode.new()
	host.add_child(player)
	var failures := _play(player, asset)
	# Live reload adds its timer with call_deferred, so keep the player until the end of the frame.
	player.queue_free()
	return failures


static func _play(player: ReciteDialogueNode, asset: ReciteDialogueResource) -> Array[String]:
	var effects: Array[Array] = []
	player.add_condition(
		MultilingualCalls.HasKeyCondition,
		func(query: MultilingualCalls.HasKeyCondition) -> bool:
			return query.種類 == MultilingualCalls.鍵Type.金
	)
	player.add_effect(
		MultilingualCalls.افتحEffect,
		func(effect: MultilingualCalls.افتحEffect, _ack: ReciteAck) -> void:
			effects.append([effect.रंग, effect.عدد])
	)
	var unhandled := player.unhandled_calls(asset)
	if not unhandled.is_empty():
		return ["Generated multilingual handlers should match the asset: %s" % [unhandled]]
	if not player.set_interpolation_values({"نام\u200cکاربر": "لیلا"}).is_ok():
		return ["The multilingual interpolation binding should install"]

	var opening := player.start(asset, "start", "")
	if not opening.is_ok():
		return ["The multilingual scene should start: %s" % opening.error()]
	var prompt := opening.outputs()
	if prompt.size() != 1 or prompt[0].get("kind") != "prompt":
		return ["The multilingual scene should open with a prompt: %s" % [prompt]]
	var choices: Array = prompt[0]["choices"]
	if (
		choices.size() != 1
		or choices[0].get("id") != "open_door"
		or not choices[0]["availability"]["is_available"]
	):
		return ["The typed Japanese condition should enable open_door: %s" % [choices]]

	var selected := player.select_choice("open_door")
	if not selected.is_ok():
		return ["Selecting open_door should reach the Cyrillic block: %s" % selected.error()]
	return _check_playback(selected.outputs(), effects)


static func _check_playback(outputs: Array, effects: Array[Array]) -> Array[String]:
	var kinds := outputs.map(func(output: Dictionary) -> String: return output["kind"])
	if kinds != ["effect", "line", "end"]:
		return ["The multilingual scene should emit an effect, line and end: %s" % [kinds]]
	var failures: Array[String] = []
	if effects != [[MultilingualCalls.Цвет.СИНИЙ, 2]]:
		failures.append("The typed Arabic effect should receive both arguments: %s" % [effects])
	var effect: Dictionary = outputs[0]["effect"]
	if (
		effect.get("function") != "افتح"
		or effect.get("mode") != "immediate"
		or (
			effect.get("args")
			!= [{"kind": "identifier", "value": "синий"}, {"kind": "integer", "value": 2}]
		)
	):
		failures.append(
			"The effect payload should retain its authored name and values: %s" % effect
		)
	var line: Dictionary = outputs[1]["line"]
	var expected_line := {
		"id": "door_open",
		"speaker": "दीपा",
		"source_text": "[強調]Bonjour, {نام\u200cکاربر}![/強調]",
		"text": "[強調]Bonjour, لیلا![/強調]",
		"metadata": [{"key": "tonalité", "value": {"kind": "string", "value": "calme"}}],
	}
	if line != expected_line:
		failures.append("The line should retain its speaker, markup and metadata: %s" % line)
	return failures
