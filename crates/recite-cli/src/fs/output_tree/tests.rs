use super::*;

#[test]
fn rejects_conflicting_and_non_relative_paths() {
    let root = Path::new("out");
    for paths in [
        ["room.yarn", "room.yarn"],
        ["room.yarn", "room.yarn/door.yarn"],
        ["room.yarn/door.yarn", "room.yarn"],
        ["Room.Yarn", "room.yarn/door.yarn"],
        ["room.yarn", "../door.yarn"],
        ["room.yarn", "/door.yarn"],
    ] {
        assert!(validate(root, paths).is_err(), "{paths:?}");
    }
    validate(root, ["room.yarn", "room/door.yarn"]).unwrap();
}

#[test]
fn staging_error_leaves_no_destination_and_can_be_retried() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("project");
    let text = b"story".as_slice();
    assert!(publish(&output, [("story", text), ("story/child", text)]).is_err());
    assert_eq!(temp.path().read_dir().unwrap().count(), 0);

    publish(&output, [("story", text)]).unwrap();
    assert_eq!(fs::read(output.join("story")).unwrap(), text);
    assert_eq!(temp.path().read_dir().unwrap().count(), 1);
}

#[test]
fn preview_checks_the_bytes_in_each_generated_name() {
    let root = Path::new("out");
    let stem = "é".repeat(124);
    validate(root, [format!("src/{stem}.recite")]).unwrap();
    let long = format!("{stem}a.recite");
    for path in [format!("src/{long}"), format!("{long}/story.yarn")] {
        assert!(validate(root, [path]).is_err());
    }
}
