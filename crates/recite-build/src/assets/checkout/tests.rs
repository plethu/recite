use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[cfg(unix)]
use std::os::unix::fs::symlink;

use super::RevisionCheckout;

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Recite",
            "-c",
            "user.email=recite@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

fn write(root: &Path, path: &str, contents: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    std::fs::write(path, contents).expect("writes");
}

/// Every file and link under `root`, as slash-separated relative paths.
fn written(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("lists") {
            let entry = entry.expect("entry");
            let path = entry.path();
            if entry.file_type().expect("file type").is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(root).expect("inside the checkout");
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

#[test]
fn a_checkout_holds_only_what_a_build_reads() {
    let repository = tempfile::tempdir().expect("tempdir");
    let root = repository.path();
    git(root, &["init", "-q", "-b", "main"]);
    write(
        root,
        "game/recite.project.toml",
        concat!(
            "format_version = 1\n",
            "[project]\n",
            "schema = \"./schema/game.json\"\n",
            "[discovery]\n",
            "source_roots = [\"dialogue\", \"voice\"]\n",
            "[[scenes]]\n",
            "id = \"harbour\"\n",
            "asset = \"build/harbour.recitec\"\n",
            "block = \"start\"\n",
        ),
    );
    write(root, "game/schema/real.json", "{}");
    write(
        root,
        "game/dialogue/main.recite",
        ":: start\n> @arrive\n  Gulls.\n-> END\n",
    );
    write(root, "game/art/sea.png", "not read");
    write(root, "game/voice/README.txt", "recorded later");
    write(root, "outside.recite", "not in the project");
    #[cfg(unix)]
    symlink("real.json", root.join("game/schema/game.json")).expect("links");
    #[cfg(not(unix))]
    write(root, "game/schema/game.json", "{}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "release"]);

    let checkout = RevisionCheckout::new(&root.join("game"), "HEAD").expect("checks out");

    let mut expected = BTreeSet::from(
        [
            "recite.project.toml",
            "dialogue/main.recite",
            "schema/game.json",
        ]
        .map(str::to_owned),
    );
    if cfg!(unix) {
        expected.insert("schema/real.json".to_owned());
    }
    assert_eq!(written(&checkout.project_root), expected);
    assert!(checkout.project_root.join("voice").is_dir());
    checkout.discover().expect("the checkout is a project");
}

#[cfg(unix)]
#[test]
fn a_schema_reached_through_a_linked_directory_is_checked_out() {
    let repository = tempfile::tempdir().expect("tempdir");
    let root = repository.path();
    git(root, &["init", "-q", "-b", "main"]);
    write(
        root,
        "recite.project.toml",
        concat!(
            "format_version = 1\n",
            "[project]\n",
            "schema = \"schemas/game.json\"\n",
            "[[scenes]]\n",
            "id = \"harbour\"\n",
            "asset = \"build/harbour.recitec\"\n",
            "block = \"start\"\n",
        ),
    );
    write(root, "shared/schemas/game.json", "{}");
    write(root, "shared/schemas/unused.json", "{}");
    write(
        root,
        "main.recite",
        ":: start\n> @arrive\n  Gulls.\n-> END\n",
    );
    symlink("shared/schemas", root.join("schemas")).expect("links");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "release"]);

    let checkout = RevisionCheckout::new(root, "HEAD").expect("checks out");

    assert_eq!(
        written(&checkout.project_root),
        BTreeSet::from(
            [
                "recite.project.toml",
                "main.recite",
                "schemas",
                "shared/schemas/game.json",
            ]
            .map(str::to_owned)
        )
    );
    checkout.discover().expect("the checkout is a project");
}
