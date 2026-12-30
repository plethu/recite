extends RefCounted

const LOCALE := "fr-FR"
const PO_PATH := "res://localisation/fr.po.txt"
const SAVE_PATH := "user://po-catalog.tres"

var failures: Array[String] = []


static func run(host: Node) -> Array[String]:
	var checks := new()
	checks._run(host)
	return checks.failures


func _run(host: Node) -> void:
	var catalog := ReciteDialogueCatalogResource.new()
	var from_bytes := ReciteDialogueCatalogResource.new()
	_require(catalog.load_po_from_path(LOCALE, PO_PATH).is_ok(), "valid res:// PO should load")
	var bytes := FileAccess.get_file_as_bytes(PO_PATH)
	_require(
		from_bytes.load_po_from_bytes(LOCALE, PO_PATH, bytes).is_ok(), "valid PO bytes should load"
	)
	_require(
		catalog.serialized_po_sources == from_bytes.serialized_po_sources,
		"path and bytes should retain the same PO source"
	)
	_check_failed_imports(catalog)
	_check_po_record_keys(host, catalog)

	_require(
		(
			catalog
			. add_plural_translation(
				LOCALE,
				"plural_line",
				"You have one letter.",
				"You have {count} letters.",
				["Vous avez une lettre.", "Vous avez {count} lettres."],
				""
			)
			. is_ok()
		),
		"a manual plural entry should use the imported plural rule"
	)
	var conflict := catalog.set_plural_forms(LOCALE, "nplurals=2; plural=(n > 1);")
	_require_localisation_error(conflict, "conflicting manual plural rule")
	_require(catalog.serialized_plural_forms.is_empty(), "rejecting a rule should preserve storage")
	_check_playback(host, catalog)

	if ResourceSaver.save(catalog, SAVE_PATH) != OK:
		failures.append("mixed PO and manual catalogue should save")
		return
	var restored := ResourceLoader.load(SAVE_PATH, "", ResourceLoader.CACHE_MODE_IGNORE)
	if not restored is ReciteDialogueCatalogResource or restored == catalog:
		failures.append("uncached reload should yield a new catalogue resource")
		return
	_check_playback(host, restored)


func _check_failed_imports(catalog: ReciteDialogueCatalogResource) -> void:
	var empty := "user://empty.po"
	_write(empty, PackedByteArray())
	_require(catalog.load_po_from_path(LOCALE, empty).is_ok(), "empty PO file should load")
	_require(
		catalog.load_po_from_bytes(LOCALE, empty, PackedByteArray()).is_ok(),
		"empty PO bytes should load"
	)
	var initial_sources := catalog.serialized_po_sources.duplicate(true)
	_require_localisation_error(
		catalog.load_po_from_path(LOCALE, "user://missing.po"), "missing PO path"
	)
	_require_localisation_error(catalog.load_po_from_path(LOCALE, "user://"), "PO directory path")
	var invalid := {
		"user://invalid-utf8.po": PackedByteArray([255]),
		"user://malformed.po": 'msgid "unfinished'.to_utf8_buffer(),
	}
	for path: String in invalid:
		var bytes: PackedByteArray = invalid[path]
		_write(path, bytes)
		var file_error := catalog.load_po_from_path(LOCALE, path)
		var bytes_error := catalog.load_po_from_bytes(LOCALE, path, bytes)
		_require_localisation_error(file_error, path)
		_require(
			file_error.error() == bytes_error.error(), "path and bytes should report the same error"
		)
	_require(
		catalog.serialized_po_sources == initial_sources,
		"failed imports should preserve the saved PO sources"
	)


func _check_po_record_keys(host: Node, catalog: ReciteDialogueCatalogResource) -> void:
	var invalid := ReciteDialogueCatalogResource.new()
	var sources := catalog.serialized_po_sources.duplicate(true)
	if sources.is_empty():
		return
	sources[0]["unexpected"] = true
	invalid.serialized_po_sources = sources
	var node := ReciteDialogueNode.new()
	host.add_child(node)
	_require_localisation_error(node.set_locale_catalog(invalid), "unknown persisted PO source key")
	node.queue_free()


func _check_playback(host: Node, catalog: ReciteDialogueCatalogResource) -> void:
	_expect_line(host, catalog, "res://dialogue/plural.recitec", "Vous avez 2 lettres.")
	_expect_line(host, catalog, "res://dialogue/basic.recitec", "Le signal se libère.")


func _expect_line(
	host: Node, catalog: ReciteDialogueCatalogResource, path: String, text: String
) -> void:
	var node := ReciteDialogueNode.new()
	host.add_child(node)
	node.queue_free()
	if not node.set_locale_catalog(catalog).is_ok():
		failures.append("mixed PO and manual catalogue should install on a node")
		return
	_require(node.set_interpolation_values({"count": 2}).is_ok(), "count binding should install")
	var asset := ReciteDialogueResource.new()
	if not asset.load_from_path(path).is_ok():
		failures.append("dialogue fixture should load: %s" % path)
		return
	var started := node.start(asset, "start", LOCALE)
	if not started.is_ok() or started.outputs().is_empty():
		failures.append("dialogue fixture should start with output: %s" % path)
		return
	var line: Dictionary = started.outputs()[0].get("line", {})
	_require(line.get("text") == text, "dialogue should render %s" % text)


func _write(path: String, bytes: PackedByteArray) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		failures.append("PO input should open for writing: %s" % path)
		return
	file.store_buffer(bytes)
	file.close()


func _require_localisation_error(result: ReciteOperationResult, label: String) -> void:
	_require(
		not result.is_ok() and result.error().get("code") == "localisation_error",
		"%s should return a structured localisation error" % label
	)


func _require(condition: bool, message: String) -> void:
	if not condition:
		failures.append(message)
