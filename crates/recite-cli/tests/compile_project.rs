#![cfg(test)]
//! `recite compile` with no `--output` rebuilds a project's scene assets, as the freshness help
//! tells writers to; elsewhere it still needs to be told where to write.

use std::fs;

use tempfile::TempDir;

use crate::support;
use support::*;

fn new_project(temp: &TempDir) -> std::path::PathBuf {
    run(recite().current_dir(temp.path()).args(["new", "story"])).assert_success();
    temp.path().join("story")
}

#[test]
fn compile_rebuilds_a_stale_project_asset_as_the_freshness_help_says() {
    let temp = TempDir::new().expect("tempdir");
    let project = new_project(&temp);
    let scene = project.join("src/main.recite");
    let source = fs::read_to_string(&scene).expect("starter scene");
    fs::write(&scene, source.replacen("stew left", "soup left", 1)).expect("edit scene");
    let stale = run(recite().current_dir(&project).args(["project", "validate"]));
    stale.assert_failure();
    stale.assert_stderr_contains("RECITE_FRESH001");
    stale.assert_stderr_contains("run `recite compile` again");

    let built = run(recite().current_dir(&project).arg("compile"));
    built.assert_success();
    built.assert_stderr_contains("built 1 asset");
    run(recite().current_dir(&project).args(["project", "validate"])).assert_success();

    // From inside the project too, as other commands look upward for it.
    run(recite().current_dir(project.join("src")).arg("compile")).assert_success();
}

#[test]
fn compile_reports_a_failed_project_build_and_keeps_the_last_good_asset() {
    let temp = TempDir::new().expect("tempdir");
    let project = new_project(&temp);
    let asset = fs::read(project.join("build/main.recitec")).expect("starter asset");
    fs::write(
        project.join("src/main.recite"),
        ":: start default speaker=innkeeper\n-> nowhere\n",
    )
    .expect("break scene");

    let failed = run(recite().current_dir(&project).arg("compile"));
    failed.assert_failure();
    failed.assert_stderr_contains("build failed; the last good asset is kept");
    assert_eq!(
        fs::read(project.join("build/main.recitec")).expect("kept asset"),
        asset
    );
}

#[test]
fn compile_needs_output_outside_a_project_or_for_its_own_sources() {
    let temp = TempDir::new().expect("tempdir");
    let outside = run(recite().current_dir(temp.path()).arg("compile"));
    outside.assert_failure();
    outside.assert_stderr_contains("pass --output");

    let project = new_project(&temp);
    let named = run(recite()
        .current_dir(&project)
        .args(["compile", "src/main.recite"]));
    named.assert_failure();
    named.assert_stderr_contains("pass --output");

    let structured =
        run(recite()
            .current_dir(&project)
            .args(["compile", "--format", "structured"]));
    structured.assert_failure();
    structured.assert_stdout_contains(r#""code":"project_discovery","operation":"write_output""#);
}
