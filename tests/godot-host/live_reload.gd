extends RefCounted

const ASSET := "res://dialogue/live.recitec"
const REBUILT := "res://dialogue/live_rebuilt.bin"


static func run(parent: Node) -> Array[String]:
	var failures: Array[String] = []
	var asset = load(ASSET)
	await parent.get_tree().process_frame
	var before := Node.get_orphan_node_ids()
	var transient := ReciteDialogueNode.new()
	parent.add_child(transient)
	if not transient.start(asset, "start", "").is_ok():
		failures.append("the short-lived dialogue should start")
	transient.free()
	await parent.get_tree().process_frame
	for id in Node.get_orphan_node_ids():
		if id not in before and instance_from_id(id) is Timer:
			failures.append("freeing a dialogue before the next frame left an orphan timer")

	var original := FileAccess.get_file_as_bytes(ASSET)
	var node = ClassDB.instantiate("ReciteDialogueNode")
	parent.add_child(node)
	var reloads: Array = []
	node.reloaded.connect(func(outputs): reloads.append(outputs))
	if not node.start(asset, "start", "").is_ok():
		failures.append("live reload fixture should start")
		node.queue_free()
		return failures
	if node.get_child_count() != 0:
		failures.append("watching for rebuilds should not add visible children")
	var first: String = node.active_content_identity()

	_write(PackedByteArray([1, 2, 3]))
	await parent.get_tree().create_timer(0.6).timeout
	if not reloads.is_empty() or node.active_content_identity() != first:
		failures.append("a rejected rebuild should leave the running dialogue alone")

	_write(FileAccess.get_file_as_bytes(REBUILT))
	await parent.get_tree().create_timer(0.6).timeout
	if reloads.size() != 1:
		failures.append("a rebuild should reach the running dialogue once, got %d" % reloads.size())
	else:
		var kinds: Array = reloads[0].map(func(output): return output["kind"])
		if kinds != ["line", "prompt"]:
			failures.append("a reload should return what is on screen, got %s" % [kinds])
		elif reloads[0][0]["line"]["text"] != "The signal fades.":
			failures.append("a reload should return the new text")
	if node.active_content_identity() == first:
		failures.append("the running dialogue should play the new version")
	if asset.content_identity() != node.active_content_identity():
		failures.append("the next dialogue should start from the new version")
	if not node.select_choice("inspect_relay").is_ok():
		failures.append("the reloaded dialogue should play on")
	node.end_session()

	# Rebuilt between conversations, and played by a paused game.
	_write(original)
	parent.get_tree().paused = true
	node.start(asset, "start", "")
	await parent.get_tree().create_timer(0.6).timeout
	parent.get_tree().paused = false
	if reloads.size() != 2 or node.active_content_identity() != first:
		failures.append("a rebuild from before the conversation should reach it while paused")
	node.queue_free()

	var early = ClassDB.instantiate("ReciteDialogueNode")
	var panel := Node.new()
	early.add_child(panel)
	panel.ready.connect(func(): early.start(asset, "start", ""))
	var early_reloads: Array = []
	early.reloaded.connect(func(outputs): early_reloads.append(outputs))
	parent.add_child(early)
	_write(FileAccess.get_file_as_bytes(REBUILT))
	await parent.get_tree().create_timer(0.6).timeout
	if early_reloads.size() != 1:
		failures.append("dialogue started while children get ready should reload")
	early.queue_free()
	_write(original)
	return failures


# Replaces the file in one step, as `recite watch` does.
static func _write(bytes: PackedByteArray) -> void:
	var path := ProjectSettings.globalize_path(ASSET)
	var file := FileAccess.open(path + ".tmp", FileAccess.WRITE)
	file.store_buffer(bytes)
	file.close()
	DirAccess.rename_absolute(path + ".tmp", path)
