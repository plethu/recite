extends RefCounted

const PICKS := ["Buy a loaf", "Leave"]


# Plays an import with the script it wrote, which the check script generates in market/game.
static func run(host: Node) -> Array[String]:
	var failures: Array[String] = []
	var recite := ReciteDialogueNode.new()
	host.add_child(recite)
	var heard: Array[String] = []
	var picks := PICKS.duplicate()
	recite.output.connect(
		func(output: ReciteOutput) -> void:
			if output.kind() == "line":
				heard.append(output.data()["line"]["text"])
			elif output.kind() == "prompt":
				var pick: String = picks.pop_front()
				for choice: Dictionary in output.data()["choices"]:
					if choice["text"] == pick:
						recite.select_choice(choice["id"])
	)
	var state := DialogueState.new()
	for handler in [state, GiveItemHandler.new(), HasItemHandler.new(), TideHandler.new()]:
		handler.attach(recite)
	var asset: ReciteDialogueResource = load("res://market/build/main.recitec")
	if not recite.unhandled_calls(asset).is_empty():
		failures.append("the import should handle every call: %s" % [recite.unhandled_calls(asset)])
	# The check script takes a warning's backtrace in the log for a failure.
	Engine.print_error_messages = false
	recite.start(asset, "", "")
	Engine.print_error_messages = true
	var expected := [
		"Hello, Ada. That's 0.5 each.",
		"Mind the water.",
		"You have 2 coins left.",
		"Another?",
		"Back again, Ada? You have 2 coins.",
		"Mind the water.",
	]
	if heard != expected:
		failures.append("the import should play its dialogue, got %s" % [heard])
	if state.gold != 2 or not state.met:
		failures.append(
			"the import should remember its variables, got %d %s" % [state.gold, state.met]
		)
	recite.free()
	return failures
