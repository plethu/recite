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
