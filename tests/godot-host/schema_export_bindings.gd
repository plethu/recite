extends RefCounted

const Exporter = preload("res://addons/recite/schema_export.gd")


static func run() -> Array[String]:
	var failures: Array[String] = []
	var root := ProjectSettings.globalize_path("user://bindings-export")
	DirAccess.make_dir_recursive_absolute(root.path_join("schema"))
	var manifest := root.path_join("recite.project.toml")
	var script := root.path_join("dialogue_calls.gd")
	var declarations := ReciteSchemaDeclarations.new()
	declarations.producer_id = "bindings-export"
	declarations.effects = {"ring": {"modes": ["immediate"]}}
	var export := func() -> Dictionary:
		var output := root.path_join("schema/schema.json")
		return Exporter.export_resource(declarations, output, OS.get_environment("RECITE_CLI"))

	var settings := 'format_version = 1\n[project]\nschema = "schema/schema.json"\n'
	_write(manifest, settings)
	if not export.call().ok or FileAccess.file_exists(script):
		failures.append("export should only write bindings that the project asks for")
	_write(manifest, settings + '[bindings.godot]\npath = "dialogue_calls.gd"\n')
	var exported: Dictionary = export.call()
	if not exported.ok or not FileAccess.get_file_as_string(script).contains("class RingEffect:"):
		failures.append("export should update the bindings: %s" % exported)
	_write(manifest, settings + '[bindings.godot]\npath = "calls.txt"\n')
	var refused: Dictionary = export.call()
	if refused.ok or not refused.error.contains("calls.txt"):
		failures.append("export should report a bindings problem: %s" % refused)
	return failures


static func _write(path: String, text: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string(text)
	file.close()
