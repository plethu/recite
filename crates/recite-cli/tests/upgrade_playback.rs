#![cfg(test)]
//! Dialogue written before schema-based plurals and inline tags must still play as written.

use std::fs;

use tempfile::TempDir;

use crate::support::*;

#[test]
fn upgrade_preserves_plural_metadata_and_literal_brackets_in_playback() {
    use recite_core::{ScalarValue, Value, compiled::FlatDialogue};
    use recite_runtime::{DialogueEvent, EmptyDialogueContext, next, start_scene};

    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    write_project_manifest(root, "");
    let source = concat!(
        ":: start default\n",
        "> plural=n @n28f2js\n",
        "  Read \\[sic\\] now.\n",
        "  ? plural=n @maf07ar\n",
        "    Take it.\n",
        "    -> END\n",
    );
    let scene = write_recite(root, "dialogue/door.recite", source);
    let play = || {
        let path = compile_project_asset(root, &scene, "door.recitec", None);
        let bytes = fs::read(path).expect("compiled scene");
        let asset = FlatDialogue::read(&bytes)
            .and_then(|asset| asset.materialize_dialogue())
            .expect("decode scene");
        let mut session = start_scene(&asset, None).expect("start");
        next(&asset, &mut session, &EmptyDialogueContext).expect("play")
    };
    let before = play();
    let DialogueEvent::Prompt {
        line: Some(line),
        choices,
    } = &before
    else {
        panic!("expected a prompt with a line");
    };
    let [choice] = choices.as_slice() else {
        panic!("expected one choice");
    };
    assert_eq!(line.id.as_str(), "n28f2js");
    assert_eq!(line.text, r"Read \[sic\] now.");
    assert_eq!(line.plural, None);
    assert_eq!(choice.id.as_str(), "maf07ar");
    assert_eq!(choice.text, "Take it.");
    for entries in [&line.metadata, &choice.metadata] {
        let [entry] = entries.as_slice() else {
            panic!("expected one metadata entry");
        };
        assert_eq!(entry.key, "plural");
        assert_eq!(entry.value, Value::Scalar(ScalarValue::from("n")));
    }
    for flags in [&["--dry-run"][..], &[], &[]] {
        recite()
            .current_dir(root)
            .args(["project", "upgrade"])
            .args(flags)
            .assert_success();
        assert_eq!(fs::read_to_string(&scene).expect("source"), source);
    }
    assert_eq!(play(), before);
}

#[test]
fn upgrade_explains_why_a_plural_line_keeps_its_binding() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    write_project_manifest(root, "");
    let source = concat!(
        ":: start default\n",
        "> plural=n bind=(count:int=$letters) @letters\n",
        "  One letter.\n",
        "  | {count} letters.\n",
        "-> END\n",
    );
    let scene = write_recite(root, "dialogue/door.recite", source);
    for _ in 0..2 {
        let output = run(recite().current_dir(root).args(["project", "upgrade"]));
        output.assert_success();
        output.assert_stderr_contains(
            "dialogue/door.recite:2 keeps `bind=` because the game already uses `plural` as metadata",
        );
        assert_eq!(fs::read_to_string(&scene).expect("source"), source);
    }
}
