#![cfg(test)]

use tempfile::TempDir;

use crate::support;
use support::*;

const SOURCE: &str = concat!(
    ":: start default speaker=hazel\n",
    "> @ffee6p8\n",
    "  Hello.\n",
    "-> END\n",
    ":: other speaker=hazel\n",
    "> @aqp0m89\n",
    "  Elsewhere.\n",
    "-> END\n",
);

const MANIFEST: &str = r#"[project]
content_set = "base"
version = "0.1.0"

[[scenes]]
id = "opening"
asset = "build/dialogue.recitec"
block = "start"
participants = ["hazel"]

[[scenes]]
id = "detour"
asset = "build/dialogue.recitec"
block = "other"
participants = ["hazel"]
"#;

fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write_recite(temp.path(), "dialogue.recite", SOURCE);
    write_project_manifest(temp.path(), MANIFEST);
    temp
}

#[test]
fn play_builds_the_project_in_memory_and_starts_a_scene() {
    let temp = project();

    let here = run(recite()
        .current_dir(temp.path())
        .args(["play", "--ui", "plain"]));
    here.assert_success();
    here.assert_stdout_contains("recite play  asset build/dialogue.recitec  block start");
    here.assert_stdout_contains("Hello.");

    let detour = run(recite()
        .arg("play")
        .arg(temp.path())
        .args(["--scene", "detour", "--ui", "plain"]));
    detour.assert_success();
    detour.assert_stdout_contains("block other");
    detour.assert_stdout_contains("Elsewhere.");

    let block = run(recite()
        .arg("play")
        .arg(temp.path())
        .args(["--scene", "opening", "--block", "other", "--ui", "plain"]));
    block.assert_success();
    block.assert_stdout_contains("block other");

    assert!(
        !temp.path().join("build").exists(),
        "playing a project writes no asset"
    );
}

#[test]
fn play_names_what_it_was_given_instead_of_a_project_or_asset() {
    let temp = project();

    run(recite()
        .current_dir(temp.path())
        .args(["play", "--scene", "missing"]))
    .assert_failure()
    .assert_stderr_contains("has no scene missing; its scenes are opening, detour");

    run(recite()
        .current_dir(temp.path())
        .args(["play", "dialogue.recite"]))
    .assert_failure()
    .assert_stderr_contains("dialogue.recite is dialogue source; play its project folder");

    let asset = compile_project_asset(
        temp.path(),
        &temp.path().join("dialogue.recite"),
        "elsewhere.recitec",
        None,
    );
    run(recite().current_dir(temp.path()).arg("play").arg(&asset))
        .assert_failure()
        .assert_stderr_contains("its scenes use build/dialogue.recitec");

    run(recite().current_dir(temp.path()).args([
        "play",
        "elsewhere.recitec",
        "--scene",
        "opening",
    ]))
    .assert_failure()
    .assert_stderr_contains("--scene picks a project scene");
}
