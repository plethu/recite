#![cfg(test)]
//! `recite block rename` renames a block's header and every divert to it, and where the manifest
//! and fixtures name it, refusing a rename it can't make safely and changing nothing then.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

fn starter() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).args(["new", "story"])).assert_success();
    let project = temp.path().join("story");
    (temp, project)
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("project file")
}

#[test]
fn renames_the_header_and_its_diverts_but_not_prose_that_shares_the_word() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    let scene = write_recite(
        temp.path(),
        "src/inn.recite",
        ":: start default\n> @ffee6p8\n  We serve_stew until midnight.\n-> serve_stew\n\n:: serve_stew\n-> END\n",
    );
    let renamed =
        run(recite()
            .current_dir(temp.path())
            .args(["block", "rename", "serve_stew", "supper"]));
    renamed.assert_success();
    renamed.assert_stderr_contains("renamed block `serve_stew` to `supper` in 1 file");
    assert_eq!(
        read(&scene),
        ":: start default\n> @ffee6p8\n  We serve_stew until midnight.\n-> supper\n\n:: supper\n-> END\n"
    );
}

#[test]
fn renaming_a_scene_start_updates_the_manifest_and_fixtures() {
    let (_temp, project) = starter();
    let listed = project.join("tests/start.toml");
    let before = read(&listed);
    let keyed = project.join("tests/keyed.toml");
    fs::write(
        &keyed,
        "# Orders the stew.\n[dialogue]\nscene = \"start\"\n\n[choices]\nstart = \"order_stew\"\n",
    )
    .expect("keyed fixture");
    run(recite()
        .current_dir(&project)
        .args(["block", "rename", "start", "arrival"]))
    .assert_success();
    assert!(read(&project.join("src/main.recite")).starts_with(":: arrival default"));
    assert!(read(&project.join("recite.project.toml")).contains("block = \"arrival\""));
    assert_eq!(read(&listed), before);
    assert_eq!(
        read(&keyed),
        "# Orders the stew.\n[dialogue]\nscene = \"start\"\n\n[choices]\narrival = \"order_stew\"\n"
    );

    run(recite()
        .current_dir(&project)
        .arg("compile")
        .args(["-o", "build/main.recitec"]))
    .assert_success();
    run(recite().current_dir(&project).args(["project", "validate"])).assert_success();
    for fixture in ["tests/start.toml", "tests/keyed.toml"] {
        run(recite().current_dir(&project).args([
            "run",
            "build/main.recitec",
            "--fixture",
            fixture,
        ]))
        .assert_success();
    }
}

#[test]
fn refuses_without_writing_a_taken_unknown_invalid_or_unchanged_name() {
    let (_temp, project) = starter();
    let before = read(&project.join("src/main.recite"));
    for (args, expected) in [
        (["serve_stew", "start"], "already has a block named `start`"),
        (["nowhere", "elsewhere"], "no file defines block `nowhere`"),
        (["serve_stew", "not a name"], "is not a valid block name"),
        (["serve_stew", "serve_stew"], "already has that name"),
    ] {
        let refused = run(recite()
            .current_dir(&project)
            .args(["block", "rename"])
            .args(args));
        refused.assert_failure();
        refused.assert_stderr_contains(expected);
        assert_eq!(read(&project.join("src/main.recite")), before);
    }
}

#[test]
fn a_name_several_files_define_is_picked_by_its_file() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    let first = write_recite(
        temp.path(),
        "src/a.recite",
        ":: start default\n-> aside\n\n:: aside\n-> END\n",
    );
    let second = write_recite(temp.path(), "src/b.recite", ":: aside\n-> END\n");
    let ambiguous = run(recite()
        .current_dir(temp.path())
        .args(["block", "rename", "aside", "detour"]));
    ambiguous.assert_failure();
    ambiguous.assert_stderr_contains("pick one as FILE::aside");

    run(recite().current_dir(temp.path()).args([
        "block",
        "rename",
        "src/b.recite::aside",
        "detour",
    ]))
    .assert_success();
    assert_eq!(read(&second), ":: detour\n-> END\n");
    assert_eq!(
        read(&first),
        ":: start default\n-> aside\n\n:: aside\n-> END\n"
    );
}

#[test]
fn a_shared_name_the_manifest_mentions_is_refused() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(
        temp.path(),
        "[[scenes]]\nid = \"inn\"\nasset = \"build/inn.recitec\"\nblock = \"aside\"\n",
    );
    write_recite(temp.path(), "src/a.recite", ":: aside default\n-> END\n");
    let second = write_recite(temp.path(), "src/b.recite", ":: aside\n-> END\n");
    let refused = run(recite().current_dir(temp.path()).args([
        "block",
        "rename",
        "src/b.recite::aside",
        "detour",
    ]));
    refused.assert_failure();
    refused.assert_stderr_contains("rename it there by hand");
    assert_eq!(read(&second), ":: aside\n-> END\n");
}

#[test]
fn structured_output_reports_the_edited_files_and_typed_refusals() {
    let (_temp, project) = starter();
    let renamed = run(recite().current_dir(&project).args([
        "block",
        "rename",
        "serve_stew",
        "supper",
        "--format",
        "structured",
    ]));
    renamed.assert_success();
    renamed.assert_stdout_contains(r#""command":"block rename","status":"success""#);
    renamed.assert_stdout_contains(r#""from":"serve_stew","to":"supper""#);
    renamed.assert_stdout_contains("main.recite");

    let refused = run(recite().current_dir(&project).args([
        "block",
        "rename",
        "nowhere",
        "x",
        "--format",
        "structured",
    ]));
    refused.assert_failure();
    refused.assert_stdout_contains(r#""code":"block_unknown","operation":"rename_block""#);
}
