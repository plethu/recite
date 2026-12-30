use std::{fs, path::Path, process::Output};

use tempfile::{Builder, TempDir, tempdir};

use crate::support::{recite, run};

fn publish(workspace: &Path, destination: &Path) -> Output {
    run(recite()
        .args(["publish-conversion", "--"])
        .arg(workspace)
        .arg(destination))
}

fn workspace(parent: &Path) -> TempDir {
    let mut builder = Builder::new();
    builder.prefix(".recite-conversion-").rand_bytes(6);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    builder.tempdir_in(parent).expect("conversion workspace")
}

#[test]
fn refuses_competing_destinations_and_moves_the_complete_tree_on_retry() {
    let parent = tempdir().unwrap();
    let workspace = workspace(parent.path());
    let staged = workspace.path().join("project");
    fs::create_dir_all(staged.join("src")).unwrap();
    fs::write(staged.join("src/story"), "converted").unwrap();
    let destination = parent.path().join("published tree");
    fs::create_dir(&destination).unwrap();
    assert!(!publish(workspace.path(), &destination).status.success());
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);

    fs::remove_dir(&destination).unwrap();
    fs::write(&destination, "replacement").unwrap();
    assert!(!publish(workspace.path(), &destination).status.success());
    assert_eq!(fs::read_to_string(&destination).unwrap(), "replacement");
    assert_eq!(
        fs::read_to_string(staged.join("src/story")).unwrap(),
        "converted"
    );

    fs::remove_file(&destination).unwrap();
    let published = publish(workspace.path(), &destination);
    assert!(published.status.success(), "{published:?}");
    assert_eq!(published.stdout, b"conversion-published\n");
    assert!(!staged.exists());
    assert_eq!(
        fs::read_to_string(destination.join("src/story")).unwrap(),
        "converted"
    );
}

#[test]
fn requires_the_fixed_project_directory_in_a_sibling_workspace() {
    let parent = tempdir().unwrap();
    let elsewhere = tempdir().unwrap();
    let workspace = workspace(parent.path());
    fs::write(workspace.path().join("project"), "file").unwrap();
    let destination = parent.path().join("published");
    assert!(!publish(workspace.path(), &destination).status.success());
    assert!(!destination.exists());

    fs::remove_file(workspace.path().join("project")).unwrap();
    fs::create_dir(workspace.path().join("project")).unwrap();
    let destination = elsewhere.path().join("published");
    assert!(!publish(workspace.path(), &destination).status.success());
    assert!(!destination.exists());

    let ordinary = parent.path().join("ordinary");
    fs::create_dir_all(ordinary.join("project")).unwrap();
    let destination = parent.path().join("published");
    assert!(!publish(&ordinary, &destination).status.success());
    assert!(ordinary.join("project").is_dir());
    assert!(!destination.exists());
}

#[cfg(unix)]
#[test]
fn refuses_links_and_nonprivate_workspace_paths() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let parent = tempdir().unwrap();
    let workspace = workspace(parent.path());
    let staged = workspace.path().join("project");
    fs::create_dir(&staged).unwrap();
    let destination = parent.path().join("published");
    symlink("missing", &destination).unwrap();
    assert!(!publish(workspace.path(), &destination).status.success());
    assert_eq!(fs::read_link(&destination).unwrap(), Path::new("missing"));
    fs::remove_file(&destination).unwrap();

    let workspace_link = parent.path().join(".recite-conversion-linked");
    symlink(workspace.path(), &workspace_link).unwrap();
    assert!(!publish(&workspace_link, &destination).status.success());
    fs::set_permissions(workspace.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!publish(workspace.path(), &destination).status.success());
    fs::set_permissions(workspace.path(), fs::Permissions::from_mode(0o700)).unwrap();

    fs::remove_dir(&staged).unwrap();
    symlink(parent.path(), &staged).unwrap();
    assert!(!publish(workspace.path(), &destination).status.success());
    assert_eq!(fs::read_link(&staged).unwrap(), parent.path());
    assert!(!destination.exists());
}
