use super::*;

#[test]
fn the_manifest_starts_its_scene_at_the_default_block() {
    assert_eq!(
        manifest("The Docks", &["Élodie", "guard"], true),
        "format_version = 1\n\n[project]\nschema = \"schema.json\"\n\n[[scenes]]\nid = \"main\"\nasset = \"build/main.recitec\"\nblock = \"The Docks\"\nparticipants = [\"Élodie\", \"guard\"]\n"
    );
}
