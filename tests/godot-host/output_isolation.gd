extends RefCounted


static func run(parent: Node) -> Array[String]:
	var failures: Array[String] = []
	_check_defaults(failures)
	var asset := ReciteDialogueResource.new()
	if not asset.load_from_path("res://dialogue/basic.recitec").is_ok():
		failures.append("output isolation fixture should load")
		return failures
	var node := ReciteDialogueNode.new()
	parent.add_child(node)
	_check_output(node, asset, failures)
	_check_error(node, failures)
	node.queue_free()
	return failures


static func _check_output(
	node: ReciteDialogueNode, asset: ReciteDialogueResource, failures: Array[String]
) -> void:
	var reread: Array[Dictionary] = []
	var second_listener: Array[Dictionary] = []
	var nested_results: Array[ReciteOperationResult] = []
	node.output.connect(
		func(output: ReciteOutput):
			var data := output.data()
			var kind := output.kind()
			if kind != data["kind"]:
				failures.append("output.kind must match its dictionary")
			data["kind"] = "changed"
			match kind:
				"line":
					data["line"]["text"] = "changed by signal"
				"prompt":
					data["choices"][0]["text"] = "changed prompt choice"
				"effect":
					data["effect"]["args"][0]["value"] = "changed signal argument"
			reread.append(output.data())
			if output.kind() != kind:
				failures.append("output.kind must be stable after data mutation")
			if reread.size() == 1:
				var nested := node.select_choice("inspect_relay")
				nested_results.append(nested)
				if nested.is_ok():
					nested.outputs()[0]["effect"]["args"][0]["value"] = "changed by caller"
	)
	node.output.connect(func(output: ReciteOutput): second_listener.append(output.data()))
	var started := node.start(asset, "start", "")
	if not started.is_ok() or nested_results.is_empty() or not nested_results[0].is_ok():
		failures.append("nested output isolation operations should succeed")
		return
	var kinds: Array = second_listener.map(func(data): return data["kind"])
	if kinds != ["line", "prompt", "effect", "line", "effect"]:
		failures.append("nested output batch must follow the complete original batch")
		return

	var nested := nested_results[0]
	if nested.outputs()[0]["effect"]["args"][0]["value"] != "relay":
		failures.append("reentrant result must retain the original effect argument")
	var initial := started.outputs()
	if initial[0]["line"]["text"] != "The signal clears.":
		failures.append("signal line mutation must not change returned output")
	if initial[1]["choices"][0]["text"] != "Inspect the relay.":
		failures.append("signal nested choice mutation must not change returned output")
	var expected := initial + nested.outputs()
	if reread != expected or second_listener != expected:
		failures.append("both listeners must see original outputs, including queued arguments")

	initial[0]["line"]["text"] = "changed direct result"
	initial.clear()
	var aggregate := started.as_dictionary()
	aggregate["outputs"][1]["choices"].clear()
	aggregate["outputs"].clear()
	aggregate["ok"] = false
	var expected_start := second_listener.slice(0, 2)
	if started.outputs() != expected_start:
		failures.append("outputs must be fresh after direct and aggregate mutations")
	var rebuilt := started.as_dictionary()
	if not rebuilt["ok"] or rebuilt["outputs"] != expected_start:
		failures.append("as_dictionary must rebuild the original success and output batch")


static func _check_error(node: ReciteDialogueNode, failures: Array[String]) -> void:
	var reread: Array[Dictionary] = []
	var second_listener: Array[Dictionary] = []
	node.adapter_error.connect(
		func(error: ReciteAdapterError):
			var data := error.data()
			var code := error.code()
			var message := error.message()
			if code != data["code"] or message != data["message"]:
				failures.append("adapter error getters must match its dictionary")
			data["code"] = "changed"
			data["message"] = "changed"
			data.erase("kind")
			reread.append(error.data())
			if error.code() != code or error.message() != message:
				failures.append("adapter error code and message must be stable after data mutation")
	)
	node.adapter_error.connect(
		func(error: ReciteAdapterError): second_listener.append(error.data())
	)
	var result := node.restore(ReciteDialogueResource.new(), PackedByteArray())
	var original := result.error()
	if result.is_ok() or original.is_empty():
		failures.append("restoring an unloaded resource should report an adapter error")
	if reread != [original] or second_listener != [original]:
		failures.append("both listeners must see the original adapter error")
	result.error().clear()
	result.as_dictionary()["error"]["code"] = "changed aggregate error"
	if result.error() != original or result.as_dictionary()["error"] != original:
		failures.append("error results must retain their data after repeated access and mutation")


static func _check_defaults(failures: Array[String]) -> void:
	var output := ReciteOutput.new()
	var error := ReciteAdapterError.new()
	var result := ReciteOperationResult.new()
	if not output.data().is_empty() or not output.kind().is_empty():
		failures.append("default output must be empty")
	if not error.data().is_empty() or not error.code().is_empty() or not error.message().is_empty():
		failures.append("default adapter error must be empty")
	var empty := {
		"ok": false,
		"outputs": [],
		"snapshot_bytes": PackedByteArray(),
		"error": {},
		"restore_outcome": {},
	}
	if result.is_ok() or result.as_dictionary() != empty:
		failures.append("default operation result must retain its empty dictionary schema")
	var catalog := ReciteDialogueCatalogResource.new()
	var success := catalog.set_plural_forms("fr", "nplurals=2; plural=(n != 1);")
	empty["ok"] = true
	if not success.is_ok() or success.as_dictionary() != empty:
		failures.append("an empty success must match the operation result dictionary schema")
