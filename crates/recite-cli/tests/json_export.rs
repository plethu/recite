#![cfg(test)]
//! `recite export --to json`, and `recite import` of what it writes.

use serde_json::{Value, json};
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
fn a_project_is_written_as_one_json_file() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    write_file(&root, "recite.project.toml", MANIFEST);
    write_file(
        &root,
        "src/road.recite",
        ":: road default speaker=hale\n> @shut\n  The mill road's shut.\n",
    );
    write_file(&root, "locales/fr.po", CATALOG);
    let mut command = recite();
    command
        .current_dir(temp.path())
        .args(["export", "mill", "--to", "json", "--output", "out"]);
    let output = run(&mut command);
    output.assert_success();
    let summary = stderr(&output);
    assert!(
        summary.contains("src/road.recite becomes mill.json"),
        "{summary}"
    );

    let written = std::fs::read_to_string(temp.path().join("out/mill.json")).expect("export");
    let document: Value = serde_json::from_str(&written).expect("JSON");
    assert!(document.get("original_names").is_none());
    assert_eq!(
        document["scenes"],
        json!([{ "id": "mill", "block": "road", "participants": ["hale"] }])
    );
    let line = &document["files"][0]["blocks"][0]["statements"][0];
    assert_eq!(
        line,
        &json!({
            "type": "line",
            "id": "shut",
            "speaker": "hale",
            "text": "The mill road's shut."
        })
    );
    let translations = &document["translations"][0];
    assert_eq!(translations["language"], "fr");
    assert_eq!(
        translations["texts"]["shut"],
        json!(["La route du moulin est fermée."])
    );
}

#[test]
fn an_exported_project_can_be_imported_and_exported_again() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    let manifest = concat!(
        "format_version = 1\n\n",
        "[project]\nschema = \"schema.json\"\n\n",
        "[discovery]\ncatalogs = [\"locales/*.po\"]\n\n",
        "[prose]\nlanguage = \"en-GB\"\n\n",
        "[[scenes]]\nid = \"mill\"\ntitle = \"The mill\"\nasset = \"build/a.recitec\"\n",
        "block = \"road\"\nparticipants = [\"hale\"]\n\n",
        "[[scenes]]\nid = \"act 2/weir\"\nasset = \"build/b.recitec\"\n",
        "block = \"weir\"\nparticipants = [\"hale\", \"orla\"]\n",
    );
    write_file(&root, "recite.project.toml", manifest);
    write_file(
        &root,
        "schema.json",
        r#"{ "schema_version": 1, "speakers": { "hale": {}, "orla": {} } }"#,
    );
    write_file(
        &root,
        "src/road.recite",
        ":: road default speaker=hale\n> @shut\n  The mill road's shut.\n-> src/weir.recite::weir\n",
    );
    write_file(
        &root,
        "src/weir.recite",
        "# Dusk.\n:: weir speaker=orla\n> @late\n  You're late.\n",
    );
    write_file(&root, "locales/fr.po", CATALOG);

    let run_in = |args: &[&str]| {
        let mut command = recite();
        command.current_dir(temp.path()).args(args);
        let output = run(&mut command);
        output.assert_success();
        stderr(&output)
    };
    run_in(&["export", "mill", "--to", "json", "--output", "out"]);
    let preview = run_in(&["import", "out/mill.json"]);
    assert!(preview.contains("becomes src/weir.recite"), "{preview}");
    run_in(&["import", "out/mill.json", "--output", "back"]);
    run_in(&["validate", "back"]);
    assert!(!temp.path().join("back/original-names.toml").exists());
    let written = std::fs::read_to_string(temp.path().join("back/recite.project.toml"));
    let written = written.expect("manifest");
    for expected in [
        "language = \"en-GB\"",
        "title = \"The mill\"",
        "asset = \"build/act_2_weir.recitec\"",
    ] {
        assert!(written.contains(expected), "{written}");
    }

    std::fs::rename(temp.path().join("mill"), temp.path().join("old")).expect("moved");
    std::fs::rename(temp.path().join("back"), temp.path().join("mill")).expect("moved");
    run_in(&["export", "mill", "--to", "json", "--output", "again"]);
    let read = |path: &str| std::fs::read_to_string(temp.path().join(path)).expect("export");
    assert_eq!(read("again/mill.json"), read("out/mill.json"));
}

#[test]
fn yarn_names_and_translation_keys_survive_a_json_project() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    write_file(
        root,
        "game/story.yarnproject",
        r#"{ "localisation": { "fr": { "strings": "fr.csv" } } }"#,
    );
    write_file(
        root,
        "game/road.yarn",
        "title: Ｍill\n---\nMorning. #line:Hello\n-> Go. #line:7Go+\n    <<stop>>\n===\n",
    );
    write_file(
        root,
        "game/fr.csv",
        "language,id,text,file,node,lineNumber,lock,comment\n\
         fr,line:Hello,Bonjour.,road.yarn,Ｍill,3,,\n\
         fr,line:7Go+,Partir.,road.yarn,Ｍill,4,,\n",
    );

    let run_in = |args: &[&str]| {
        run(recite().current_dir(root).args(args)).assert_success();
    };
    let read = |path: &str| std::fs::read_to_string(root.join(path)).expect(path);
    run_in(&["import", "game", "--output", "first"]);
    run_in(&["export", "first", "--to", "yarn", "--output", "direct"]);
    run_in(&["export", "first", "--to", "json", "--output", "json"]);
    let document: Value = serde_json::from_str(&read("json/first.json")).expect("JSON");
    let choice_id = document["original_names"]["ids"]
        .as_object()
        .expect("IDs")
        .iter()
        .find(|(_, original)| **original == "7Go+")
        .expect("original choice")
        .0;
    assert_ne!(choice_id, "7Go+");
    assert_eq!(
        document["original_names"],
        json!({
            "from": "yarn",
            "blocks": { "Mill": "Ｍill" },
            "ids": { "hello": "Hello", (choice_id): "7Go+" }
        })
    );
    assert_eq!(document["scenes"][0]["block"], "Mill");
    assert_eq!(
        document["translations"][0]["texts"],
        json!({ "hello": ["Bonjour."], (choice_id): ["Partir."] })
    );
    run_in(&["import", "json/first.json", "--output", "back"]);
    run_in(&["export", "back", "--to", "yarn", "--output", "restored"]);

    let yarn = read("direct/road.yarn");
    for spelling in ["title: Ｍill", "#line:Hello", "#line:7Go+"] {
        assert!(yarn.contains(spelling), "{yarn}");
    }
    let table = read("direct/locales/fr.csv");
    assert!(table.contains("line:Hello,Bonjour."), "{table}");
    assert!(table.contains("line:7Go+,Partir."), "{table}");
    assert_eq!(read("restored/road.yarn"), yarn);
    assert_eq!(read("restored/locales/fr.csv"), table);
    assert_eq!(
        read("back/original-names.toml"),
        read("first/original-names.toml")
    );
}
