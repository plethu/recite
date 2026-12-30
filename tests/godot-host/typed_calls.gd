extends RefCounted

const ASSET := "res://dialogue/calls.recitec"


# Plays the dialogue through calls/dialogue_calls.gd, which the check script regenerates.
class Player:
	extends Node
	signal continued

	var recite := ReciteDialogueNode.new()
	var heard: Array[String] = []
	var failed: Array[String] = []
	var held: ReciteAck

	func _ready() -> void:
		add_child(recite)
		recite.output.connect(record_output)
		recite.effect_failed.connect(
			func(effect: Dictionary, reason: String) -> void:
				failed.append("%s: %s" % [effect["function"], reason])
		)

	func record_output(output: ReciteOutput) -> void:
		if output.kind() == "line":
			heard.append(output.data()["line"]["text"])

	func answer_conditions() -> void:
		recite.add_condition(
			DialogueCalls.FeelsCondition,
			func(feels: DialogueCalls.FeelsCondition) -> bool:
				return feels.mood == DialogueCalls.Mood.ANGRY
		)
		recite.add_condition(
			DialogueCalls.MoodOfCondition,
			func(of: DialogueCalls.MoodOfCondition) -> DialogueCalls.Mood:
				if of.who == DialogueCalls.Speakers.FERRY_MAN:
					return DialogueCalls.Mood.CALM
				return DialogueCalls.Mood.ANGRY
		)

	func handle_everything() -> void:
		answer_conditions()
		recite.add_effect(
			DialogueCalls.RingEffect,
			func(ring: DialogueCalls.RingEffect, _ack: ReciteAck) -> void:
				heard.append("ring %s %s" % [ring.loud, ring.pitch])
		)
		recite.add_effect(DialogueCalls.GiveItemEffect, hold)

	func hold(give: DialogueCalls.GiveItemEffect, ack: ReciteAck) -> void:
		heard.append("give %s %d" % [give.item, give.count])
		held = ack

	func complete_when_continued(_give: DialogueCalls.GiveItemEffect, ack: ReciteAck) -> void:
		await continued
		ack.complete()

	func start() -> void:
		recite.end_session()
		recite.start(load(ASSET), "start", "")

	# The check script takes an error's backtrace in the log for a failure.
	func start_quietly() -> void:
		Engine.print_error_messages = false
		start()
		Engine.print_error_messages = true


var failures: Array[String] = []
var parent: Node


static func run(host: Node) -> Array[String]:
	var checks := new()
	checks.parent = host
	checks._plays_through_generated_types()
	checks._delivers_effects_without_output_listeners()
	checks._acknowledges_only_its_own_effect()
	checks._skips_what_has_no_handler()
	await checks._continues_when_nothing_can_acknowledge()
	await checks._waits_for_a_handler_that_awaits()
	checks._lists_every_unhandled_call()
	checks._refuses_other_types()
	return checks.failures


func _player() -> Player:
	var player := Player.new()
	parent.add_child(player)
	return player


func _expect(actual: Array, expected: Array, message: String) -> void:
	if actual != expected:
		failures.append("%s, got %s" % [message, actual])


func _plays_through_generated_types() -> void:
	var player := _player()
	player.handle_everything()
	player.start()
	_expect(player.heard, ["ring true 1.5", "give lamp 2"], "a blocking effect should wait")
	player.held.complete()
	player.held.complete()
	_expect(
		player.heard,
		["ring true 1.5", "give lamp 2", "Angry.", "Calm.", "ring false 0.5"],
		"typed calls should play the dialogue"
	)
	_expect(player.failed, [], "typed calls should not fail")
	player.free()


func _delivers_effects_without_output_listeners() -> void:
	var player := _player()
	player.recite.output.disconnect(player.record_output)
	player.handle_everything()
	player.start()
	_expect(player.heard, ["ring true 1.5", "give lamp 2"], "effects should run without listeners")
	player.held.complete()
	_expect(
		player.heard,
		["ring true 1.5", "give lamp 2", "ring false 0.5"],
		"a blocking acknowledgement should continue to deferred effects without listeners"
	)
	_expect(player.failed, [], "effects should succeed without output listeners")
	player.free()


func _acknowledges_only_its_own_effect() -> void:
	var player := _player()
	player.handle_everything()
	player.start()
	var late := player.held
	player.heard.clear()
	player.start()
	late.complete()
	_expect(
		player.heard, ["ring true 1.5", "give lamp 2"], "a late acknowledgement should do nothing"
	)
	player.held.fail("the player walked off")
	if not player.heard.has("Calm."):
		failures.append("a failed effect should let its conversation continue")
	_expect(player.failed, [], "failing an effect is the game's own choice")
	player.free()


func _skips_what_has_no_handler() -> void:
	var player := _player()
	player.answer_conditions()
	player.recite.add_effect(
		DialogueCalls.RingEffect,
		func(_ring: DialogueCalls.RingEffect, _ack: ReciteAck) -> void: pass
	)
	player.start_quietly()
	_expect(player.failed, ["give_item: it has no handler"], "a missing handler should be reported")
	if not player.heard.has("Calm."):
		failures.append("a missing handler should not stop the conversation")
	player.free()


func _continues_when_nothing_can_acknowledge() -> void:
	var player := _player()
	player.handle_everything()
	var forget := func(_give: DialogueCalls.GiveItemEffect, _ack: ReciteAck) -> void: pass
	var crash := func(_give: DialogueCalls.GiveItemEffect, _ack: ReciteAck) -> void:
		var missing: Node = null
		missing.queue_free()
	for handler in [forget, crash]:
		player.recite.add_effect(DialogueCalls.GiveItemEffect, handler)
		player.heard.clear()
		player.failed.clear()
		Engine.print_error_messages = false
		player.start()
		await parent.get_tree().process_frame
		Engine.print_error_messages = true
		_expect(
			player.failed,
			["give_item: its handler stopped without completing it"],
			"a handler that never acknowledges should be reported"
		)
		if not player.heard.has("Calm."):
			failures.append("a handler that never acknowledges should not stop the conversation")

	var other := _player()
	player.recite.add_effect(DialogueCalls.GiveItemEffect, other.hold)
	other.free()
	player.failed.clear()
	player.start_quietly()
	_expect(
		player.failed,
		["give_item: its handler has been freed"],
		"a freed handler should be reported"
	)
	player.free()


func _waits_for_a_handler_that_awaits() -> void:
	var player := _player()
	player.handle_everything()
	player.recite.add_effect(DialogueCalls.GiveItemEffect, player.complete_when_continued)
	player.start()
	await parent.get_tree().process_frame
	_expect(player.heard, ["ring true 1.5"], "the conversation should wait for the handler")
	player.continued.emit()
	if not player.heard.has("Calm.") or not player.failed.is_empty():
		failures.append("the conversation should continue after the handler")
	player.free()


func _lists_every_unhandled_call() -> void:
	var player := _player()
	var asset: ReciteDialogueResource = load(ASSET)
	player.recite.add_effect(DialogueCalls.GiveItemEffect, player.hold)
	player.recite.leave_effect("ring")
	player.recite.register_condition("feels", func(_query: Dictionary) -> bool: return true)
	_expect(
		Array(player.recite.unhandled_calls(asset)),
		["condition `mood_of` has no handler"],
		"unhandled calls should be listed"
	)
	player.handle_everything()
	_expect(Array(player.recite.unhandled_calls(asset)), [], "everything should be handled")
	if player.recite.unhandled_calls(ReciteDialogueResource.new()).is_empty():
		failures.append("an asset that did not load should not pass")
	player.free()


func _refuses_other_types() -> void:
	var player := _player()
	Engine.print_error_messages = false
	player.recite.add_effect(DialogueCalls.FeelsCondition, player.hold)
	player.recite.add_effect(DialogueCalls.Speakers, player.hold)
	player.recite.add_condition(DialogueCalls.RingEffect, player.hold)
	Engine.print_error_messages = true
	if player.recite.unhandled_calls(load(ASSET)).size() != 4:
		failures.append("only generated types of the right kind should be accepted")
	player.free()
