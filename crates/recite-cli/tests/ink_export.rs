#![cfg(test)]
//! `recite export --format ink`.

use tempfile::TempDir;

use crate::support;
use support::*;

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[discovery]\n",
    "catalogs = [\"locales/*.po\"]\n\n",
    "[[scenes]]\n",
    "id = \"mill\"\n",
    "asset = \"build/mill.recitec\"\n",
    "block = \"road\"\n",
    "participants = [\"hale\"]\n",
);

const CATALOG: &str = concat!(
    "msgid \"\"\n",
    "msgstr \"\"\n",
    "\"Language: fr\\n\"\n",
    "\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
    "msgctxt \"shut\"\n",
    "msgid \"The mill road's shut.\"\n",
    "msgstr \"La route du moulin est fermée.\"\n",
);

#[test]
fn a_project_is_written_as_a_story_for_each_language() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    write_file(&root, "recite.project.toml", MANIFEST);
    // `main.ink` is the story's own file, so this source's needs another name.
    write_file(
        &root,
        "src/main.recite",
        ":: gate\n> @open\n  Open.\n:: road default speaker=hale\n> @shut\n  The mill road's shut.\n",
    );
    write_file(&root, "locales/fr.po", CATALOG);
    let mut command = recite();
    command
        .current_dir(temp.path())
        .args(["export", "mill", "--format", "ink", "--output", "out"]);
    run(&mut command).assert_success();

    let read = |path: &str| {
        std::fs::read_to_string(temp.path().join("out").join(path)).expect("exported file")
    };
    assert_eq!(
        read("_main.ink"),
        concat!(
            "=== gate ===\nOpen. #id:open\n-> END\n\n",
            "=== road ===\nThe mill road's shut. #id:shut #speaker:hale\n-> END\n",
        )
    );
    assert_eq!(read("main.ink"), "INCLUDE _main.ink\n\n-> road\n");
    assert!(read("locales/fr/_main.ink").contains("La route du moulin est fermée. #id:shut"));
    assert_eq!(read("locales/fr/main.ink"), read("main.ink"));
}
