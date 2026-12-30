use super::fallback::copy;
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
fn a_failed_copy_is_retryable_and_an_existing_destination_is_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("stage");
    let output = dir.path().join("output");
    assert!(copy(&staged, &output).is_err());
    assert!(!output.exists());
    fs::create_dir_all(staged.join("src")).unwrap();
    fs::write(staged.join("src/story"), "original").unwrap();
    #[cfg(unix)]
    {
        let link = staged.join("src/link");
        use std::os::unix::fs::symlink;
        symlink(&output, &link).unwrap();
        assert!(copy(&staged, &output).is_err());
        assert!(!output.exists());
        fs::remove_file(link).unwrap();
    }
    copy(&staged, &output).unwrap();
    fs::write(output.join("src/story"), "edited").unwrap();
    assert!(copy(&staged, &output).is_err());
    assert_eq!(
        fs::read_to_string(output.join("src/story")).unwrap(),
        "edited"
    );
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
fn rollback_leaves_entries_added_by_another_writer() {
    use super::fallback::{Created, rollback};

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("project");
    fs::create_dir(&output).unwrap();
    let own = output.join("converted");
    fs::write(&own, "converted").unwrap();
    let created = vec![Created::Folder(output.clone()), Created::File(own.clone())];

    let other = output.join("unrelated");
    fs::write(&other, "keep").unwrap();
    rollback(created);

    assert!(!own.exists());
    assert_eq!(fs::read_to_string(other).unwrap(), "keep");
}
