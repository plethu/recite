use super::*;

#[test]
fn publication_requires_a_new_folder_outside_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    fs::create_dir_all(source.join("scenes")).unwrap();
    let existing = dir.path().join("project");
    fs::write(&existing, "keep").unwrap();
    for invalid in [
        source.join("scenes/converted"),
        dir.path().join("missing/converted"),
        existing.clone(),
        PathBuf::new(),
    ] {
        assert!(destination(&source, &invalid).is_err());
    }
    assert_eq!(fs::read_to_string(existing).unwrap(), "keep");
    let output = dir.path().join("converted");
    assert_eq!(
        destination(&source, &output).unwrap(),
        dir.path().canonicalize().unwrap().join("converted")
    );
    assert!(!output.exists());
}

#[test]
fn publication_refuses_a_destination_created_after_review() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    let staged = dir.path().join("stage");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("story"), "converted").unwrap();

    let output = destination(&source, &dir.path().join("converted")).unwrap();
    fs::create_dir(&output).unwrap();
    assert_eq!(
        publish(&staged, &output).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read_dir(&output).unwrap().count(), 0);
    fs::write(output.join("story"), "someone else's work").unwrap();
    assert!(publish(&staged, &output).is_err());
    assert_eq!(
        fs::read_to_string(output.join("story")).unwrap(),
        "someone else's work"
    );
    fs::remove_file(output.join("story")).unwrap();
    fs::remove_dir(&output).unwrap();

    publish(&staged, &output).unwrap();
    assert_eq!(
        fs::read_to_string(output.join("story")).unwrap(),
        "converted"
    );
}

#[test]
fn failed_publication_preserves_the_staged_project_and_can_be_retried() {
    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("stage");
    let output = dir.path().join("project");
    fs::create_dir_all(staged.join("src")).unwrap();
    fs::write(staged.join("src/story"), "converted").unwrap();
    fs::write(&output, "keep").unwrap();

    assert!(publish(&staged, &output).is_err());
    assert_eq!(fs::read_to_string(&output).unwrap(), "keep");
    assert_eq!(
        fs::read_to_string(staged.join("src/story")).unwrap(),
        "converted"
    );

    fs::remove_file(&output).unwrap();
    publish(&staged, &output).unwrap();
    assert!(!staged.exists());
    assert_eq!(
        fs::read_to_string(output.join("src/story")).unwrap(),
        "converted"
    );
}

#[cfg(unix)]
#[test]
fn publication_never_replaces_a_dangling_link() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("stage");
    let output = dir.path().join("project");
    fs::create_dir(&staged).unwrap();
    symlink("missing", &output).unwrap();
    assert!(publish(&staged, &output).is_err());
    assert_eq!(fs::read_link(&output).unwrap(), Path::new("missing"));
    assert!(staged.is_dir());
}

#[cfg(unix)]
#[test]
fn staging_is_private_even_in_a_shared_parent() {
    use std::os::unix::fs::PermissionsExt;

    let parent = tempfile::tempdir().unwrap();
    let stage = workspace(parent.path()).unwrap();
    assert_eq!(stage.path().parent(), Some(parent.path()));
    assert_eq!(
        stage.path().metadata().unwrap().permissions().mode() & 0o077,
        0
    );
}
