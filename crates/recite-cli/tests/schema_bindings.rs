//! `recite schema bindings`, and what keeps the file it writes current.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::support::{OutputExt, recite, run};

const BINDINGS: &str = "Assets/Dialogue/Calls.cs";

fn project(settings: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().expect("creates a project");
    let root = temp.path().to_owned();
    fs::write(
        root.join("recite.project.toml"),
        format!("format_version = 1\n[project]\nschema = \"schema.json\"\n{settings}"),
    )
    .expect("writes the manifest");
    write_schema(&root, "give_item");
    (temp, root)
}

fn unity(path: &str) -> String {
    format!("[bindings.unity]\npath = \"{path}\"\nnamespace = \"Game\"\n")
}

fn write_schema(root: &Path, effect: &str) {
    fs::write(
        root.join("schema.toml"),
        format!(
            "schema_version = 1\n[producer]\nid = \"tests\"\n[effects.{effect}]\nmodes = [\"blocking\"]\n"
        ),
    )
    .expect("writes the schema");
    run(recite().current_dir(root).args([
        "schema",
        "export",
        "--schema",
        "schema.toml",
        "--output",
        "schema.json",
    ]))
    .assert_success();
}

#[test]
fn bindings_are_written_once_and_checked_against_the_schema() {
    let (_temp, root) = project(&unity(BINDINGS));
    let bindings = || run(recite().current_dir(&root).args(["schema", "bindings"]));
    let check = || {
        run(recite()
            .current_dir(&root)
            .args(["project", "validate", "--fresh", "."]))
    };
    check().assert_stderr_contains("'Assets/Dialogue/Calls.cs' doesn't match the schema");

    let written = bindings();
    written.assert_success();
    written.assert_stdout_contains("Wrote ");
    let text = fs::read_to_string(root.join(BINDINGS)).expect("reads the bindings");
    assert!(text.contains("public struct GiveItemEffect : IReciteEffect"));
    bindings().assert_stdout_contains("is up to date");
    check().assert_success();

    fs::write(root.join(BINDINGS), text.replace('\n', "\r\n")).expect("changes line endings");
    check().assert_success();

    write_schema(&root, "take_item");
    let stale = check();
    assert!(!stale.status.success());
    stale.assert_stderr_contains("RECITE_FRESH005");
    stale.assert_stderr_contains("= help: run `recite schema bindings`");
}

#[test]
fn a_project_has_to_say_where_bindings_go() {
    let (_temp, root) = project("");
    let output = run(recite().current_dir(&root).args(["schema", "bindings"]));
    assert!(!output.status.success());
    output.assert_stderr_contains(
        "set path under [bindings.unity], [bindings.godot] or [bindings.typescript]",
    );
}

#[test]
fn bindings_stay_inside_the_project() {
    let (_temp, root) = project(&unity("../Calls.cs"));
    let output = run(recite().current_dir(&root).args(["schema", "bindings"]));
    assert!(!output.status.success());
    output.assert_stderr_contains("has to be a .cs file inside the project");
}

#[test]
fn typescript_bindings_cannot_go_in_a_declaration_file() {
    let (_temp, root) = project("[bindings.typescript]\npath = \"src/calls.d.ts\"\n");
    let output = run(recite().current_dir(&root).args(["schema", "bindings"]));
    assert!(!output.status.success());
    output.assert_stderr_contains("has to be a .ts file inside the project");
}

#[test]
fn a_project_can_have_bindings_for_several_targets() {
    let godot = "[bindings.godot]\npath = \"calls.gd\"\n";
    let typescript = "[bindings.typescript]\npath = \"src/calls.ts\"\n";
    let (_temp, root) = project(&(unity(BINDINGS) + godot + typescript));
    run(recite().current_dir(&root).args(["schema", "bindings"])).assert_success();
    let script = fs::read_to_string(root.join("calls.gd")).expect("reads the script");
    assert!(script.contains("class GiveItemEffect:"));
    let module = fs::read_to_string(root.join("src/calls.ts")).expect("reads the module");
    assert!(module.contains("giveItem: EffectHandler;"));

    fs::remove_file(root.join("calls.gd")).expect("removes the script");
    let check = run(recite()
        .current_dir(&root)
        .args(["project", "validate", "--fresh", "."]));
    assert!(!check.status.success());
    check.assert_stderr_contains("'calls.gd' doesn't match the schema");
    check.assert_stderr_contains("recite.project.toml:8");
}
