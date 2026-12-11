#![cfg(test)]
//! `recite new` writes a project whose scene validates, plays from its fixture and is covered by
//! it as created, and never overwrites an existing file.

use std::fs;

use tempfile::TempDir;

use crate::support;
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
    output.assert_run_selected("order_stew");
    output.assert_stdout_contains("pour_bowl");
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

#[test]
fn the_starter_readme_lists_a_check_loop_that_works_as_written() {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).args(["new", "story"])).assert_success();
    let project = temp.path().join("story");
    // Write a line without an ID first, as the README tells a writer to.
    let scene = project.join("src/main.recite");
    let source = fs::read_to_string(&scene).expect("scene");
    fs::write(
        &scene,
        source.replacen(
            "> @pour_bowl",
            "> speaker=innkeeper\n  Mind the step.\n\n> @pour_bowl",
            1,
        ),
    )
    .expect("new line");

    let readme = fs::read_to_string(project.join("README.md")).expect("readme");
    let block = readme
        .split("```sh\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the README's command block");
    let commands = block
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>();
    assert!(commands.len() >= 4, "{commands:?}");
    for command in commands {
        let mut words = command.split_whitespace();
        assert_eq!(words.next(), Some("recite"), "{command}");
        let output = run(recite().current_dir(&project).args(words));
        assert!(
            output.status.success(),
            "`{command}` failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn new_keeps_a_folder_s_own_readme() {
    let temp = TempDir::new().expect("tempdir");
    write_file(temp.path(), "README.md", "# Mine\n");
    run(recite().current_dir(temp.path()).arg("new")).assert_success();
    assert_eq!(
        fs::read_to_string(temp.path().join("README.md")).expect("kept readme"),
        "# Mine\n"
    );
}
