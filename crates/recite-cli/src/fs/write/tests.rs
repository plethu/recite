use std::fs;

use tempfile::TempDir;

use super::{stage, write_staged, write_staged_asset, write_staged_together};

fn read(path: &std::path::Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn entries(temp: &TempDir) -> usize {
    fs::read_dir(temp.path()).map_or(0, Iterator::count)
}

#[test]
fn a_replaced_file_gets_its_original_back() {
    let temp = TempDir::new().expect("tempdir");
    let path = temp.path().join("scene.recite");
    fs::write(&path, "old").expect("write");

    let staged = stage(path.clone(), "new").expect("stage");
    assert_eq!(read(&path), "old");
    fs::rename(&staged.temp, &staged.target).expect("replace");
    assert_eq!(read(&path), "new");
    staged.restore().expect("restore");
    assert_eq!(read(&path), "old");
    assert_eq!(entries(&temp), 1);

    let created = temp.path().join("new.recite");
    let staged = stage(created.clone(), "new").expect("stage");
    fs::rename(&staged.temp, &staged.target).expect("replace");
    staged.restore().expect("restore");
    assert!(!created.exists());
}

#[cfg(unix)]
#[test]
fn a_symlinked_file_is_written_through_and_keeps_its_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let temp = TempDir::new().expect("tempdir");
    let real = temp.path().join("real.recite");
    let link = temp.path().join("link.recite");
    fs::write(&real, "old").expect("write");
    fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).expect("chmod");
    symlink(&real, &link).expect("symlink");

    write_staged_together(&[(link.as_path(), "new")]).expect("write");
    let link = fs::symlink_metadata(&link).expect("link");
    assert!(link.is_symlink());
    assert_eq!(read(&real), "new");
    let mode = fs::metadata(&real).expect("metadata").permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    assert_eq!(entries(&temp), 2);
}

#[test]
fn a_file_named_twice_in_one_change_is_refused_before_anything_is_written() {
    let temp = TempDir::new().expect("tempdir");
    let path = temp.path().join("fr.toml");
    fs::write(&path, "old").expect("write");

    let written = write_staged_together(&[(path.as_path(), "first"), (path.as_path(), "second")]);
    assert!(written.is_err());
    assert_eq!(read(&path), "old");
    assert_eq!(entries(&temp), 1);
}

#[test]
fn only_text_keeps_the_byte_order_mark_of_the_file_it_replaces() {
    let temp = TempDir::new().expect("tempdir");
    let path = temp.path().join("output");
    fs::write(&path, "\u{feff}old").expect("write");

    write_staged(&path, "new").expect("text");
    assert_eq!(read(&path), "\u{feff}new");
    write_staged_asset(&path, b"asset").expect("asset");
    assert_eq!(read(&path), "asset");
}
