#![cfg(test)]
//! `recite new` writes a project whose scene validates, plays from its fixture and is covered by
//! it as created, and never overwrites an existing file.

use std::fs;

use tempfile::TempDir;

mod support;
use support::*;

#[test]
fn new_project_validates_and_runs_its_fixture_as_created() {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).args(["new", "story"]))
        .assert_success()
        .assert_stderr("ok  created a project in story\nnext: cd story && recite play\n");
    let project = temp.path().join("story");

    run(recite().current_dir(&project).arg("validate")).assert_success();
    run(recite().current_dir(&project).args(["project", "validate"])).assert_success();
    let output = run(recite().current_dir(&project).args([
        "run",
        "build/main.recitec",
        "--fixture",
        "tests/start.toml",
    ]));
    output.assert_success();
    output.assert_run_selected("choice_look");
    output.assert_stdout_contains("look_around_line");
    run(recite()
        .current_dir(&project)
        .args(["coverage", "build/main.recitec"]))
    .assert_success()
    .assert_stdout_contains("lines: 2 of 2 delivered");
    run(recite()
        .current_dir(&project)
        .args(["compile", "-o", "build/main.recitec"]))
    .assert_success();
    run(recite().current_dir(&project).args(["project", "validate"])).assert_success();
}

#[test]
fn new_in_the_current_folder_suggests_playing_it_here() {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).arg("new"))
        .assert_success()
        .assert_stderr("ok  created a project in .\nnext: recite play\n");
    assert!(temp.path().join("recite.project.toml").is_file());
}

#[test]
fn new_refuses_before_writing_when_any_file_exists() {
    let temp = TempDir::new().expect("tempdir");
    write_file(temp.path(), "tests/start.toml", "# mine\n");
    let output = run(recite().current_dir(temp.path()).arg("new"));
    output.assert_failure();
    output.assert_stderr_contains("start.toml already exists");
    assert!(!temp.path().join("recite.project.toml").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("tests/start.toml")).expect("kept file"),
        "# mine\n"
    );
}
