extends SceneTree


# Prints the type names Godot won't let a script declare again.
func _init() -> void:
	var names := ClassDB.get_class_list()
	for type in range(TYPE_NIL + 1, TYPE_MAX):
		if not type_string(type) in names:
			names.append(type_string(type))
	names.sort()
	for name in names:
		if name[0] == name[0].to_upper():
			print("type ", name)
	quit()
