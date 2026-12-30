extends RefCounted


static func run(parent: Node) -> Array[String]:
	var failures: Array[String] = []
	_check_defaults(failures)
	var node := ReciteDialogueNode.new()
	parent.add_child(node)
	var original := load("res://dialogue/typed_original.recitec") as ReciteDialogueResource
	_check_playback(node, original, failures)
	_check_reasons(node, failures)
	_check_plural(node, failures)
	_check_fallback(node, original, failures)
	node.free()
	return failures


static func _require(failures: Array[String], condition: bool, message: String) -> void:
	if not condition:
		failures.append(message)


static func _check_defaults(failures: Array[String]) -> void:
	var empty := ReciteOperationResult.new()
	var outputs: Array[ReciteOutput] = empty.typed_outputs()
	_require(failures, outputs.is_empty() and empty.resume_fallback() == null, "empty typed result")
	_check_kinds(ReciteOutput.new(), failures)
	for class_name_value: String in [
		"ReciteLine",
		"RecitePrompt",
		"ReciteChoice",
		"ReciteChoiceAvailability",
		"ReciteChoiceAvailabilityReason",
		"ReciteChoiceAvailabilityReasonTree",
		"ReciteEffect",
		"ReciteEnding",
		"ReciteResumeFallback",
	]:
		_require(
			failures,
			(
				ClassDB.is_parent_class(class_name_value, "RefCounted")
				and not ClassDB.can_instantiate(class_name_value)
			),
			"typed output views should be non-instantiable RefCounted classes: " + class_name_value
		)


static func _check_kinds(output: ReciteOutput, failures: Array[String]) -> void:
	var kind := output.kind()
	_require(
		failures,
		(
			(output.as_line() != null) == (kind == "line")
			and (output.as_prompt() != null) == (kind == "prompt")
			and (output.as_effect() != null) == (kind == "effect")
			and (output.as_ending() != null) == (kind == "end")
		),
		"typed output should only cast to its own kind: " + kind
	)


static func _check_batch(result: ReciteOperationResult, failures: Array[String]) -> void:
	var outputs := result.typed_outputs()
	var legacy := result.outputs()
	var data: Array[Dictionary] = []
	for output in outputs:
		_check_kinds(output, failures)
		data.append(output.data())
	_require(failures, data == legacy, "typed batch should preserve legacy order and data")
	outputs.clear()
	_require(failures, result.typed_outputs().size() == legacy.size(), "fresh typed batch array")


static func _check_line(line: ReciteLine, data: Dictionary, failures: Array[String]) -> void:
	var plural: Dictionary = line.plural()
	plural.clear()
	line.metadata().clear()
	_require(
		failures,
		(
			line.id() == data.id
			and line.text() == data.text
			and line.source_text() == data.source_text
			and line.has_speaker() == (data.speaker != null)
			and line.speaker() == (data.speaker if data.speaker != null else "")
		),
		"typed line fields should match the legacy line"
	)
	_require(
		failures,
		(
			line.metadata() == data.metadata
			and line.has_plural() == data.has("plural")
			and line.plural() == data.get("plural", {})
		),
		"typed line metadata and nested plural should be fresh and match legacy data"
	)


static func _check_effect(effect: ReciteEffect, data: Dictionary, failures: Array[String]) -> void:
	var args := effect.args()
	if not args.is_empty():
		args[0]["value"] = "changed"
	effect.source_span().clear()
	_require(
		failures,
		(
			effect.id() == data.id
			and effect.mode() == data.mode
			and effect.function() == data.function
			and effect.args() == data.args
			and effect.source_span() == data.source_span
		),
		"typed effect should retain its exact arguments and span"
	)


static func _check_playback(
	node: ReciteDialogueNode, asset: ReciteDialogueResource, failures: Array[String]
) -> void:
	var started := node.start(asset, "start", "fr-CA")
	_check_batch(started, failures)
	if not started.is_ok():
		failures.append("typed playback fixture should start")
		return
	var opening := started.typed_outputs()[0].as_prompt()
	var legacy: Dictionary = started.outputs()[0]
	var choices: Array[ReciteChoice] = opening.choices()
	var kept: ReciteChoice = choices[0]
	var other: ReciteChoice = choices[1]
	choices.clear()
	_check_line(opening.line(), legacy.line, failures)
	var choice: Dictionary = legacy.choices[0]
	kept.metadata().clear()
	_require(
		failures,
		(
			opening.choices().size() == 2
			and kept.id() == choice.id
			and kept.text() == choice.text
			and kept.source_text() == choice.source_text
			and kept.metadata() == choice.metadata
			and kept.echo() == choice.echo
			and kept.has_echo_line_id()
			and kept.echo_line_id() == choice.echo_line_id
			and other.echo() == "selected_text"
			and not other.has_echo_line_id()
			and other.echo_line_id().is_empty()
		),
		"typed choices should keep text, metadata and echo fields"
	)
	var picked := node.select_choice(kept.id())
	_check_batch(picked, failures)
	var effect: ReciteEffect
	var effect_data: Dictionary
	for output: ReciteOutput in picked.typed_outputs():
		if output.kind() == "line":
			_check_line(output.as_line(), output.data().line, failures)
		if output.kind() == "effect":
			effect = output.as_effect()
			effect_data = output.data().effect
	if effect == null:
		failures.append("selecting the typed choice should request a blocking effect")
		node.end_session()
		return
	var done := node.acknowledge_effect(effect.id(), true, "")
	_check_batch(done, failures)
	var ending: ReciteEnding = done.typed_outputs()[0].as_ending()
	var deferred: Array[ReciteEffect] = ending.deferred_effects()
	var retained: ReciteEffect = deferred[0]
	deferred.clear()
	_require(failures, ending.deferred_effects().size() == 1, "fresh ending effect array")
	node.end_session()
	picked = null
	done = null
	started = null
	opening = null
	ending = null
	_check_effect(effect, effect_data, failures)
	_require(
		failures,
		(
			retained.function() == "finished_work"
			and retained.args()[0].value == "done"
			and kept.id() == "continue"
		),
		"typed choice and deferred effect should outlive their result and session"
	)


static func _check_reasons(node: ReciteDialogueNode, failures: Array[String]) -> void:
	var asset := load("res://dialogue/reasons.recitec") as ReciteDialogueResource
	node.register_condition("trust_gte", func(_query: Dictionary) -> bool: return false)
	var result := node.start(asset, "start", "")
	if not result.is_ok():
		failures.append("reason fixture should start")
		return
	var prompt: RecitePrompt = result.typed_outputs()[0].as_prompt()
	var choices: Array[ReciteChoice] = prompt.choices()
	var legacy: Array = result.outputs()[0].choices
	var available: ReciteChoiceAvailability = choices[3].availability()
	_require(
		failures,
		(
			available.is_available()
			and not available.has_primary_reason()
			and not available.has_reason_tree()
			and available.primary_reason() == null
			and available.reason_tree() == null
		),
		"available choice should have no reason objects"
	)
	var named: ReciteChoiceAvailability = choices[0].availability()
	var reason: ReciteChoiceAvailabilityReason = named.primary_reason()
	_require(
		failures, not named.is_available() and named.has_primary_reason(), "typed primary reason"
	)
	_check_reason(reason, legacy[0].availability.primary_reason, failures)
	for index in range(3):
		var availability: ReciteChoiceAvailability = choices[index].availability()
		_require(
			failures, availability.has_reason_tree(), "typed unavailable choice must have a tree"
		)
		_check_tree(availability.reason_tree(), legacy[index].availability.reason_tree, failures)
	node.end_session()
	result = null
	prompt = null
	choices.clear()
	named = null
	_check_reason(reason, legacy[0].availability.primary_reason, failures)


static func _check_reason(
	reason: ReciteChoiceAvailabilityReason, data: Dictionary, failures: Array[String]
) -> void:
	var args := reason.args()
	args.append({"name": "changed"})
	if reason.origin() != null:
		var origin: Dictionary = reason.origin()
		origin["kind"] = "changed"
		if origin.has("args") and not origin["args"].is_empty():
			origin["args"][0]["value"] = "changed"
	_require(
		failures,
		(
			reason.id() == data.id
			and reason.source_text() == data.source_text
			and reason.text() == data.text
			and reason.args() == data.args
			and reason.origin() == data.origin
		),
		"typed reason should keep original text, arguments and origin"
	)


static func _check_tree(
	tree: ReciteChoiceAvailabilityReasonTree, data: Dictionary, failures: Array[String]
) -> void:
	var children: Array[ReciteChoiceAvailabilityReasonTree] = tree.children()
	var legacy: Array = data.get("children", [])
	_require(
		failures,
		tree.kind() == data.kind and children.size() == legacy.size(),
		"typed reason tree shape"
	)
	for index in range(legacy.size()):
		_check_tree(children[index], legacy[index], failures)
	children.clear()
	_require(failures, tree.children().size() == legacy.size(), "fresh reason child array")
	if data.has("reason"):
		_check_reason(tree.reason(), data.reason, failures)
	else:
		_require(failures, tree.reason() == null, "non-reason nodes should have a null reason")
	_require(
		failures,
		(
			tree.has_source_text() == data.has("source_text")
			and tree.source_text() == data.get("source_text", "")
		),
		"typed requirement source text should match legacy"
	)


static func _check_plural(node: ReciteDialogueNode, failures: Array[String]) -> void:
	var asset := load("res://dialogue/plural.recitec") as ReciteDialogueResource
	node.set_interpolation_values({"count": 2})
	var result := node.start(asset, "start", "")
	if not result.is_ok():
		failures.append("typed plural fixture should start")
		return
	var line: ReciteLine = result.typed_outputs()[0].as_line()
	line.plural()["resolution"]["attempts"].append({"locale": "changed"})
	_check_line(line, result.outputs()[0].line, failures)
	node.end_session()


static func _check_fallback(
	node: ReciteDialogueNode, original: ReciteDialogueResource, failures: Array[String]
) -> void:
	var changed := load("res://dialogue/typed_outputs.recitec") as ReciteDialogueResource
	if (
		not node.start(original, "start", "fr-CA").is_ok()
		or not node.select_choice("continue").is_ok()
	):
		failures.append("fallback fixture should reach its blocking effect")
		return
	var snapshot := node.snapshot()
	_check_batch(snapshot, failures)
	node.end_session()
	var result := node.restore(changed, snapshot.snapshot_bytes())
	_check_batch(result, failures)
	var fallback: ReciteResumeFallback = result.resume_fallback()
	if fallback == null:
		failures.append(
			(
				"changed blocking effect should cause a typed fallback: %s %s"
				% [result.error(), result.restore_outcome()]
			)
		)
		return
	var data := result.restore_outcome()
	var pending: ReciteEffect = fallback.pending_effect()
	var deferred: Array[ReciteEffect] = fallback.deferred_effects()
	var retained: ReciteEffect = deferred[0]
	result.resume_fallback().landmark().clear()
	fallback.reason_landmark().clear()
	fallback.selected_choice_history().clear()
	deferred.clear()
	result = null
	_require(
		failures,
		(
			fallback.outcome() == data.outcome
			and fallback.reason() == data.reason
			and fallback.block_id() == data.block_id
			and fallback.block_available() == data.block_available
			and fallback.has_locale()
			and fallback.locale() == data.locale
			and fallback.has_landmark()
			and fallback.landmark() == data.landmark
			and fallback.has_reason_landmark()
			and fallback.reason_landmark() == data.reason_landmark
			and not fallback.has_required_level()
			and fallback.required_level().is_empty()
			and not fallback.has_allowed_level()
			and fallback.allowed_level().is_empty()
			and fallback.selected_choice_history() == PackedStringArray(["continue"])
			and fallback.selected_choice_history() == data.selected_choice_history
			and fallback.deferred_effects().size() == 1
		),
		"typed fallback should retain its fields and return fresh collections"
	)
	fallback = null
	_check_effect(pending, data.pending_effect, failures)
	_check_effect(retained, data.deferred_effects[0], failures)
