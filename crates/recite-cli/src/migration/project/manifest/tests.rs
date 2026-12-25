use super::*;

#[test]
fn the_manifest_starts_its_scene_at_the_default_block() {
    let scene = Scene {
        id: "main",
        title: None,
        presentation: None,
        asset: asset("main"),
        block: "The Docks",
        participants: vec!["Élodie", "guard"],
        cinematic_scene: None,
    };
    assert_eq!(
        manifest(&[scene], None, true, None),
        "format_version = 1\n\n[project]\nschema = \"schema.json\"\n\n[[scenes]]\nid = \"main\"\nasset = \"build/main.recitec\"\nblock = \"The Docks\"\nparticipants = [\"Élodie\", \"guard\"]\n"
    );
}

#[test]
fn file_names_are_safe_and_never_shared() {
    let mut names = FileNames::new(5);
    let taken = ["ca@valencia", "../intro", "Intro", "intro", "市場"].map(|name| names.take(name));
    assert_eq!(
        taken,
        ["ca_valencia", "___intro", "Intro", "intro_2", "市場"]
    );
}

#[test]
fn files_of_one_name_sort_in_order() {
    let mut names = FileNames::new(12);
    let taken = [(); 12].map(|()| format!("{}.po", names.take("pl")));
    assert!(taken.is_sorted(), "{taken:?}");
}
