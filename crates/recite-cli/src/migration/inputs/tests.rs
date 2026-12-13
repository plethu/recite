use super::*;

#[test]
fn inputs_are_named_from_the_folder_they_share() {
    let paths = [
        "/game/story/north/input.twee",
        "/game/story/south/input.twee",
    ]
    .map(PathBuf::from);
    let shared = shared_folder(&paths);
    assert_eq!(shared, Path::new("/game/story"));
    let south = paths[1]
        .strip_prefix(&shared)
        .expect("under the shared folder");
    assert_eq!(slash_path(south), Some("south/input.twee".to_owned()));
    assert_eq!(
        shared_folder(&[PathBuf::from("/game/story/input.twee")]),
        Path::new("/game/story")
    );
}

#[test]
fn dot_segments_resolve_by_name() {
    assert_eq!(
        lexical(Path::new("/game/./story/../scenes/a.ink")),
        Path::new("/game/scenes/a.ink")
    );
}
