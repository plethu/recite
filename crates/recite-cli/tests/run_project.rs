#![cfg(test)]
//! Inside a project, `recite run` and `recite trace` play its scene with its fixture when given
//! neither, and ask for one by listing them when the project offers several.

use std::fs;

use tempfile::TempDir;

use crate::support;
use support::*;

fn starter() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).args(["new", "story"])).assert_success();
    let project = temp.path().join("story");
    (temp, project)
}

#[test]
fn a_new_project_runs_and_traces_with_no_arguments() {
    let (_temp, project) = starter();
    let played = run(recite().current_dir(&project).arg("run"));
    played.assert_success();
    played.assert_run_selected("order_stew");

    let traced = run(recite().current_dir(&project).arg("trace"));
    traced.assert_success();
    traced.assert_stdout_contains(r#""block": "start""#);

    let structured = run(recite()
        .current_dir(&project)
        .args(["run", "--format", "structured"]));
    structured.assert_success();
    structured.assert_stdout_contains(r#""command":"run","status":"success""#);
}

#[test]
fn several_selected_fixtures_are_listed_until_one_is_passed() {
    let (_temp, project) = starter();
    fs::copy(
        project.join("tests/start.toml"),
        project.join("tests/second.toml"),
    )
    .expect("second fixture");
    let refused = run(recite().current_dir(&project).arg("run"));
    refused.assert_failure();
    refused.assert_stderr_contains("pass --fixture");
    refused.assert_stderr_contains("tests/second.toml, tests/start.toml");

    run(recite()
        .current_dir(&project)
        .args(["run", "--fixture", "tests/start.toml"]))
    .assert_success();
}

#[test]
fn scenes_in_several_assets_are_listed_until_one_is_passed() {
    let (_temp, project) = starter();
    let manifest = project.join("recite.project.toml");
    let text = fs::read_to_string(&manifest).expect("manifest");
    fs::write(
        &manifest,
        format!(
            "{text}\n[[scenes]]\nid = \"cellar\"\nasset = \"build/cellar.recitec\"\nblock = \"start\"\nparticipants = [\"innkeeper\"]\n"
        ),
    )
    .expect("second scene");
    let refused = run(recite().current_dir(&project).arg("run"));
    refused.assert_failure();
    refused.assert_stderr_contains("pass one scene's compiled asset");
    refused.assert_stderr_contains("build/cellar.recitec, build/main.recitec");

    run(recite()
        .current_dir(&project)
        .args(["run", "build/main.recitec"]))
    .assert_success();
}

#[test]
fn outside_a_project_run_still_needs_an_asset_and_a_fixture() {
    let (_temp, project) = starter();
    let elsewhere = TempDir::new().expect("tempdir");
    let refused = run(recite().current_dir(elsewhere.path()).arg("run"));
    refused.assert_failure();
    refused.assert_stderr_contains("pass a compiled asset");

    fs::copy(
        project.join("build/main.recitec"),
        elsewhere.path().join("main.recitec"),
    )
    .expect("asset outside the project");
    let refused = run(recite().current_dir(elsewhere.path()).args([
        "run",
        "main.recitec",
        "--block",
        "start",
    ]));
    refused.assert_failure();
    refused.assert_stderr_contains("pass --fixture");
}

#[test]
fn a_fixture_naming_a_scene_runs_from_that_scene() {
    let (_temp, project) = starter();
    let manifest = project.join("recite.project.toml");
    let text = fs::read_to_string(&manifest).expect("manifest");
    fs::write(
        &manifest,
        format!(
            "{text}\n[[scenes]]\nid = \"supper\"\nasset = \"build/main.recitec\"\nblock = \"serve_stew\"\nparticipants = [\"innkeeper\"]\n"
        ),
    )
    .expect("second scene");
    fs::write(
        project.join("supper.toml"),
        "[dialogue]\nscene = \"supper\"\n",
    )
    .expect("fixture");

    let traced = run(recite()
        .current_dir(&project)
        .args(["trace", "--fixture", "supper.toml"]));
    traced.assert_success();
    traced.assert_stdout_contains(r#""block": "serve_stew""#);

    // The scene's own asset, given explicitly, still starts at the scene's block.
    let explicit = run(recite().current_dir(&project).args([
        "trace",
        "--fixture",
        "supper.toml",
        "build/main.recitec",
    ]));
    explicit.assert_success();
    explicit.assert_stdout_contains(r#""block": "serve_stew""#);

    // Without the scene, two scenes start this asset, so the block is asked for.
    fs::write(project.join("supper.toml"), "").expect("unnamed fixture");
    let refused = run(recite().current_dir(&project).args([
        "trace",
        "--fixture",
        "supper.toml",
        "build/main.recitec",
    ]));
    refused.assert_failure();
    refused.assert_stderr_contains("pass --block");
}
