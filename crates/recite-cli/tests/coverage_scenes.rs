#![cfg(test)]

use std::path::Path;
use std::process::Output;

use tempfile::TempDir;

use crate::support;
use support::*;

const ISLAND: &str = concat!(
    ":: north default\n",
    "> @gale\n",
    "  A gale.\n",
    ":if calm()\n",
    "  -> inn\n",
    ":else\n",
    "  -> END\n",
    ":: south\n",
    "> @sun\n",
    "  Sun.\n",
    ":if calm()\n",
    "  > @still\n",
    "    Still.\n",
    "-> inn\n",
    ":: inn\n",
    ":if not calm()\n",
    "  > @draughty\n",
    "    A draught.\n",
    "> @bed\n",
    "  A bed?\n",
    ":if full()\n",
    "  :if not full()\n",
    "    > @never\n",
    "      Never.\n",
    "-> END\n",
    ":: ruin\n",
    "> @ghost\n",
    "  Boo.\n",
    "-> END\n",
);

const FIXTURES: [(&str, &str); 2] = [
    (
        "tests/north.toml",
        "[dialogue]\nscene = \"north\"\n[conditions]\n\"calm()\" = false\n",
    ),
    (
        "tests/south.toml",
        "[dialogue]\nscene = \"south\"\n[conditions]\n\"calm()\" = true\n\"full()\" = true\n",
    ),
];

fn island() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    let scenes = ["north", "south"]
        .map(|id| {
            format!(
                "[[scenes]]\nid = \"{id}\"\nasset = \"build/{id}.recitec\"\nblock = \"{id}\"\nparticipants = [\"mara\"]\n"
            )
        })
        .concat();
    write_file(
        temp.path(),
        "recite.project.toml",
        &format!(
            "format_version = 1\n[discovery]\nsource_roots = [\"src\"]\nfixtures = [\"tests/*.toml\"]\n{scenes}"
        ),
    );
    for folder in ["src", "tests"] {
        std::fs::create_dir_all(temp.path().join(folder)).expect("folder");
    }
    write_file(temp.path(), "src/island.recite", ISLAND);
    for (path, text) in FIXTURES {
        write_file(temp.path(), path, text);
    }
    run(recite().current_dir(temp.path()).arg("compile")).assert_success();
    temp
}

fn here(root: &Path, args: &[&str]) -> Output {
    run(recite().current_dir(root).arg("coverage").args(args))
}

#[test]
fn each_scene_reports_its_own_blocks_and_the_project_the_rest() {
    let temp = island();
    let output = here(temp.path(), &[]);
    output.assert_success();
    let text = String::from_utf8(output.stdout.clone()).expect("utf-8");
    let (north, south) = text
        .split_once("\n\nbuild/south.recitec")
        .expect("one report for each scene");
    assert!(north.contains("blocks: 1 of 2 entered"), "{north}");
    assert!(!north.contains("@sun"), "{north}");
    assert!(south.contains("blocks: 2 of 2 entered"), "{south}");
    assert!(!south.contains("@gale"), "{south}");
    assert!(
        text.ends_with(
            "\ncan't be reached from any scene:\n  block ruin at src/island.recite:26:1, and everything in it\n"
        ),
        "{text}"
    );

    let errors = String::from_utf8(output.stderr).expect("utf-8");
    assert_eq!(
        errors.matches("this branch never runs").count(),
        1,
        "both scenes rule out `never`, and only one rules out `draughty`: {errors}"
    );
    assert!(errors.contains("`not full()` can't be true"), "{errors}");
}

#[test]
fn a_required_unit_is_met_by_any_scene() {
    let temp = island();
    write_file(temp.path(), "met.toml", "lines = [\"gale\", \"sun\"]\n");
    here(temp.path(), &["--require", "met.toml"]).assert_success();

    write_file(
        temp.path(),
        "unmet.toml",
        "blocks = [\"attic\"]\nlines = [\"gale\", \"never\", \"ghost\"]\n",
    );
    let unmet = here(temp.path(), &["--require", "unmet.toml"]);
    unmet.assert_failure();
    let text = String::from_utf8(unmet.stdout).expect("utf-8");
    assert!(
        text.ends_with(concat!(
            "required but not visited:\n",
            "  block attic is not in the compiled dialogue\n",
            "  line @never; no fixture can reach it\n",
            "  line @ghost; no fixture can reach it\n",
        )),
        "{text}"
    );
}

#[test]
fn a_scene_compiled_from_other_text_is_read_for_itself() {
    let temp = island();
    let south = temp.path().join("build/south.recitec");
    let kept = std::fs::read(&south).expect("asset");
    write_file(
        temp.path(),
        "src/island.recite",
        &ISLAND.replace("@bed", "@cot"),
    );
    run(recite().current_dir(temp.path()).arg("compile")).assert_success();
    std::fs::write(&south, kept).expect("an older asset");
    write_file(temp.path(), "beds.toml", "lines = [\"bed\"]\n");
    here(temp.path(), &["--require", "beds.toml"]).assert_success();
    let north = here(temp.path(), &[]);
    north.assert_stdout_contains("line @cot at");
}

#[test]
fn a_project_not_yet_compiled_is_told_its_asset_is_missing() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(
        temp.path(),
        concat!(
            "[discovery]\nfixtures = [\"tests/*.toml\"]\n",
            "[[scenes]]\nid = \"start\"\nasset = \"build/start.recitec\"\nblock = \"start\"\n",
        ),
    );
    write_file(
        temp.path(),
        "tests/a.toml",
        "[dialogue]\nscene = \"start\"\n",
    );
    for command in ["coverage", "run", "trace"] {
        let output = run(recite().arg(command).current_dir(temp.path()));
        output.assert_failure();
        output.assert_stderr_contains("build/start.recitec");
    }
}
