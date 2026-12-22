#![cfg(test)]

use std::path::Path;
use std::process::Output;

use tempfile::TempDir;

use crate::support;
use support::*;

const FERRY: &str = concat!(
    ":: dock default\n",
    "> @hail\n",
    "  Going across?\n",
    "  ? requires=(has_ticket()) @board\n",
    "    Board.\n",
    "    -> crossing\n",
    "  ? @buy\n",
    "    One ticket.\n",
    "    -> buying\n",
    ":: buying\n",
    ":if rich()\n",
    "  ! blocking take_fare()\n",
    "  > bind=(cost:int=$fare) @sold\n",
    "    That's {cost}.\n",
    ":else\n",
    "  :if rich()\n",
    "    > @odd\n",
    "      Odd.\n",
    "  > @poor\n",
    "    Not enough.\n",
    "-> dock\n",
    ":: crossing\n",
    "> @water\n",
    "  Water, everywhere.\n",
    "-> END\n",
    ":: stall\n",
    "> @fish\n",
    "  Fresh fish.\n",
    "-> END\n",
);

/// A project with one scene, `ferry`, whose fixtures `pattern` selects.
fn ferry(pattern: &str) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write_file(
        temp.path(),
        "recite.project.toml",
        &format!(
            concat!(
                "format_version = 1\n",
                "[discovery]\nsource_roots = [\"src\"]\nfixtures = [\"{}\"]\n",
                "[[scenes]]\nid = \"ferry\"\nasset = \"build/ferry.recitec\"\n",
                "block = \"dock\"\nparticipants = [\"mara\"]\n",
            ),
            pattern
        ),
    );
    std::fs::create_dir_all(temp.path().join("src")).expect("source folder");
    write_file(temp.path(), "src/ferry.recite", FERRY);
    run(recite().current_dir(temp.path()).arg("compile")).assert_success();
    temp
}

fn here(root: &Path, args: &[&str]) -> Output {
    run(recite().current_dir(root).arg("coverage").args(args))
}

#[test]
fn generated_fixtures_reach_everything_that_can_be_reached() {
    let temp = ferry("tests/*.toml");
    let generated = here(temp.path(), &["--generate-missing"]);
    generated.assert_success();
    generated.assert_stderr_contains("wrote tests/ferry-sold.toml to reach line @sold");
    let sold = std::fs::read_to_string(temp.path().join("tests/ferry-sold.toml")).expect("fixture");
    assert_eq!(
        sold,
        concat!(
            "[dialogue]\nscene = \"ferry\"\nchoices = [\"buy\", \"board\"]\n\n",
            "[conditions]\n\"has_ticket()\" = [false, true]\n\"rich()\" = true\n\n",
            "[effects]\nauto_ack_blocking = true\n\n",
            "[interpolation_values]\nfare = { int = 1 }\n",
        )
    );
    run(recite()
        .current_dir(temp.path())
        .args(["run", "--fixture", "tests/ferry-sold.toml"]))
    .assert_success();

    let after = here(temp.path(), &[]);
    after.assert_success();
    let text = stdout(&after);
    assert!(!text.contains("not reached by these fixtures"), "{text}");
    let unreachable = text
        .split_once("can't be reached from dock, whatever the game's state:\n")
        .expect("unreachable items")
        .1;
    assert_eq!(
        unreachable,
        concat!(
            "  block stall at src/ferry.recite:26:1, and everything in it\n",
            "  arm src/ferry.recite:16:3#then at src/ferry.recite:16:3\n",
            "  line @odd at src/ferry.recite:17:5\n",
        )
    );
    after.assert_stderr_contains("RECITE_PROJECT013");
    after.assert_stderr_contains("`not rich()` is true (src/ferry.recite:11:1)");

    let again = here(temp.path(), &["--generate-missing"]);
    again.assert_stderr_contains("no fixtures to write");
    let written = std::fs::read_dir(temp.path().join("tests"))
        .expect("tests")
        .count();
    assert_eq!(written, 2);
}

#[test]
fn a_generated_fixture_never_replaces_a_file() {
    let temp = ferry("tests/*.toml");
    std::fs::create_dir_all(temp.path().join("tests")).expect("tests folder");
    write_file(temp.path(), "tests/ferry-water.toml", "[conditions]\n");
    here(temp.path(), &["--generate-missing"])
        .assert_stderr_contains("wrote tests/ferry-water-2.toml");
    assert_eq!(
        std::fs::read_to_string(temp.path().join("tests/ferry-water.toml")).expect("fixture"),
        "[conditions]\n"
    );
}

#[test]
fn a_fixture_the_project_would_not_run_is_not_written() {
    let temp = ferry("tests/play-*.toml");
    let refused = here(temp.path(), &["--generate-missing"]);
    refused.assert_failure();
    refused.assert_stderr_contains("doesn't select tests/ferry-water.toml");
    assert!(!temp.path().join("tests").exists());
}

#[test]
fn a_required_unit_nothing_can_reach_says_so() {
    let temp = ferry("tests/*.toml");
    here(temp.path(), &["--generate-missing"]).assert_success();
    write_file(
        temp.path(),
        "required.toml",
        "lines = [\"odd\", \"sold\"]\n",
    );
    let unmet = here(temp.path(), &["--require", "required.toml"]);
    unmet.assert_failure();
    assert!(
        stdout(&unmet)
            .ends_with("required but not visited:\n  line @odd; no fixture can reach it\n"),
        "{}",
        stdout(&unmet)
    );
}

#[test]
fn a_part_with_no_way_to_the_end_is_named_instead_of_written() {
    let temp = ferry("tests/*.toml");
    let looping = FERRY
        .replace("-> dock\n:: crossing", "-> stall\n:: crossing")
        .replace("  Fresh fish.\n-> END\n", "  Fresh fish.\n-> stall\n");
    write_file(temp.path(), "src/ferry.recite", &looping);
    run(recite().current_dir(temp.path()).arg("compile")).assert_success();
    let generated = here(temp.path(), &["--generate-missing"]);
    generated.assert_success();
    generated.assert_stderr_contains("no fixture for line @fish: found no way through it to END");
    generated.assert_stderr_contains("the scene can't end once it enters block 'buying'");
}

#[test]
fn a_project_without_fixtures_is_told_how_to_get_some() {
    let temp = ferry("tests/*.toml");
    let none = here(temp.path(), &[]);
    none.assert_failure();
    none.assert_stderr_contains("generate some with --generate-missing");
}

#[test]
fn generating_measures_every_fixture_the_project_has() {
    let temp = ferry("tests/*.toml");
    let narrowed = here(
        temp.path(),
        &["--generate-missing", "--fixture", "tests/some.toml"],
    );
    narrowed.assert_failure();
    narrowed.assert_stderr_contains("cannot be used with");
}

#[test]
fn a_generated_fixture_goes_to_the_first_folder_the_project_would_run_it_from() {
    let temp = ferry("play/walk-*.toml\", \"tests/*.toml");
    here(temp.path(), &["--generate-missing"]).assert_success();
    assert!(temp.path().join("tests/ferry-water.toml").exists());
    assert!(!temp.path().join("play").exists());
}
