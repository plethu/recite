#![cfg(test)]
//! `recite export --format twee`.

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
fn a_project_is_written_as_one_file_for_each_language() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    write_file(&root, "recite.project.toml", MANIFEST);
    write_file(&root, "src/gate.recite", ":: gate\n> @open\n  Open.\n");
    write_file(
        &root,
        "src/road.recite",
        ":: road default speaker=hale\n> @shut\n  The mill road's shut.\n",
    );
    write_file(&root, "locales/fr.po", CATALOG);
    let mut command = recite();
    command
        .current_dir(temp.path())
        .args(["export", "mill", "--format", "twee", "--output", "out"]);
    let output = run(&mut command);
    output.assert_success();
    let summary = stderr(&output);
    assert!(
        summary.contains("src/gate.recite becomes mill.twee"),
        "{summary}"
    );
    assert!(
        summary.contains("src/road.recite becomes mill.twee"),
        "{summary}"
    );

    let read = |name: &str| {
        std::fs::read_to_string(temp.path().join("out").join(name)).expect("exported file")
    };
    let story = read("mill.twee");
    assert!(story.contains("\"start\": \"road\""), "{story}");
    assert!(
        story.ends_with("\n:: gate\nOpen.\n\n:: road\nhale: The mill road's shut.\n"),
        "{story}"
    );
    assert!(read("mill.fr.twee").ends_with("\nhale: La route du moulin est fermée.\n"));
}
