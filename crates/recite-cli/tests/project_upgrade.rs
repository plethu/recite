#![cfg(test)]
//! `recite project upgrade` carries a whole project across Recite's breaking changes.

use std::fs;

use tempfile::TempDir;

use crate::support;
use support::*;

const SCHEMA_SOURCE: &str = concat!(
    "schema_version = 1\n\n[producer]\nid = \"inn\"\n\n",
    "[inputs.player_name]\ntype = \"string\"\n",
);

const SCENE: &str = concat!(
    ":: start default\n",
    "> bind=(name:string=$player_name) @greet\n",
    "  Welcome back, {name}.\n",
    "> bind=(count:int=$letters) bind=(name:string=$player_name) @letters\n",
    "  {name} has one letter.\n",
    "  | {name} has {count} letters.\n",
    "-> END\n",
);

const FRENCH: &str =
    "msgctxt \"greet\"\nmsgid \"Welcome back, {name}.\"\nmsgstr \"Bon retour, {name}.\"\n";

const UPGRADED: &str = concat!(
    ":: start default\n",
    "> @greet\n",
    "  Welcome back, {player_name}.\n",
    "> plural=letters @letters\n",
    "  {player_name} has one letter.\n",
    "  | {player_name} has {letters} letters.\n",
    "-> END\n",
);

fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(
        temp.path(),
        "[project]\nschema = \"schema/inn.schema.json\"\n\n[discovery]\ncatalogs = [\"locales/*.po\"]\n",
    );
    write_file(temp.path(), "schema/inn.toml", SCHEMA_SOURCE);
    recite()
        .current_dir(temp.path())
        .args([
            "schema",
            "export",
            "--schema",
            "schema/inn.toml",
            "--output",
        ])
        .arg("schema/inn.schema.json")
        .assert_success();
    write_recite(temp.path(), "dialogue/inn.recite", SCENE);
    write_file(temp.path(), "locales/fr.po", FRENCH);
    temp
}

fn read(temp: &TempDir, relative: &str) -> String {
    fs::read_to_string(temp.path().join(relative)).expect("read project file")
}

#[test]
fn a_schema_source_receives_the_inputs_and_the_project_still_validates() {
    let temp = project();
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "--schema-source", "schema/inn.toml"])
        .assert_success()
        .assert_stderr(concat!(
            "declared input `letters` as int in schema/inn.toml\n",
            "moved 2 lines and choices to the game's inputs\n",
            "changed schema/inn.toml\n",
            "changed schema/inn.schema.json\n",
            "changed dialogue/inn.recite\n",
            "changed locales/fr.po\n",
        ));

    assert_eq!(read(&temp, "dialogue/inn.recite"), UPGRADED);
    assert_eq!(
        read(&temp, "locales/fr.po"),
        FRENCH.replace("{name}", "{player_name}")
    );
    assert_eq!(
        read(&temp, "schema/inn.toml"),
        format!("{SCHEMA_SOURCE}\n[inputs.letters]\ntype = \"int\"\n")
    );
    recite()
        .current_dir(temp.path())
        .arg("validate")
        .assert_success();
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade"])
        .assert_success()
        .assert_stderr("nothing to upgrade; the project is current\n");
}

#[test]
fn without_a_schema_source_lines_needing_new_inputs_keep_bind() {
    let temp = project();
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "--dry-run"])
        .assert_success()
        .assert_stderr(concat!(
            "would move 1 line or choice to the game's inputs\n",
            "dialogue/inn.recite:4 keeps `bind=` until the schema declares `letters` (int)\n",
            "note  declare these inputs where the schema is made and run the upgrade again, ",
            "or pass --schema-source with the TOML it is exported from\n",
            "would change dialogue/inn.recite\n",
            "     2 - > bind=(name:string=$player_name) @greet\n",
            "     3 -   Welcome back, {name}.\n",
            "     2 + > @greet\n",
            "     3 +   Welcome back, {player_name}.\n",
            "would change locales/fr.po\n",
            "     2 - msgid \"Welcome back, {name}.\"\n",
            "     3 - msgstr \"Bon retour, {name}.\"\n",
            "     2 + msgid \"Welcome back, {player_name}.\"\n",
            "     3 + msgstr \"Bon retour, {player_name}.\"\n",
        ));
    assert_eq!(read(&temp, "dialogue/inn.recite"), SCENE);
    assert_eq!(read(&temp, "locales/fr.po"), FRENCH);
}

#[test]
fn a_schema_source_that_does_not_export_the_project_schema_is_refused() {
    let temp = project();
    write_file(
        temp.path(),
        "schema/other.toml",
        "schema_version = 1\n\n[producer]\nid = \"other\"\n",
    );
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "--schema-source", "schema/other.toml"])
        .output()
        .expect("run recite")
        .assert_failure()
        .assert_stderr(
            "error: schema/other.toml is not the source of the project's schema; export it with `recite schema export` first\n",
        );
    assert_eq!(read(&temp, "dialogue/inn.recite"), SCENE);
}

#[test]
fn a_schema_source_for_a_project_without_a_schema_is_refused() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "[discovery]\n");
    write_recite(temp.path(), "dialogue/inn.recite", SCENE);
    write_file(temp.path(), "schema/inn.toml", SCHEMA_SOURCE);
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "--schema-source", "schema/inn.toml"])
        .output()
        .expect("run recite")
        .assert_failure()
        .assert_stderr(
            "error: the project names no schema, so its lines need no declarations; leave out --schema-source schema/inn.toml\n",
        );
    assert_eq!(read(&temp, "dialogue/inn.recite"), SCENE);
}
