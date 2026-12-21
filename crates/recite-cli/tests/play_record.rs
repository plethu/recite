//! `recite play --record` writes a play down as a fixture, and repairs one that has fallen behind.

#![cfg(test)]

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Output, Stdio};

use tempfile::TempDir;

use crate::support;
use support::*;

const GATE: &str = concat!(
    ":: gate default speaker=guard\n",
    "> @shut\n",
    "  The gate is shut.\n",
    "  ? requires=(has_key(player)) @unlock\n",
    "    Unlock it.\n",
    "    -> yard\n",
    "  ? @wait\n",
    "    Wait.\n",
    "    -> gate\n",
    ":: yard\n",
    "! blocking open_gate(main)\n",
    ":match mood(dog)\n",
    "  :case asleep\n",
    "    > @slipped\n",
    "      Slipped past.\n",
    "  :case awake\n",
    "    > @barked\n",
    "      It barks.\n",
    "-> END\n",
);

const MANIFEST: &str = concat!(
    "[discovery]\nfixtures = [\"tests/*.toml\"]\n\n",
    "[[scenes]]\nid = \"arrival\"\nasset = \"build/gate.recitec\"\nblock = \"gate\"\n",
    "participants = [\"guard\"]\n",
);

fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), MANIFEST);
    write_recite(temp.path(), "gate.recite", GATE);
    temp
}

fn record(root: &Path, answers: &str) -> Output {
    let mut child = recite()
        .current_dir(root)
        .args(["play", "--ui", "plain", "--record", "tests/gate.toml"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn recite play");
    // A play that stops early closes the pipe before reading everything.
    let _ = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(answers.as_bytes());
    child.wait_with_output().expect("wait")
}

fn run_fixture(root: &Path) -> Output {
    run(recite().current_dir(root).arg("compile")).assert_success();
    run(recite()
        .current_dir(root)
        .args(["run", "--fixture", "tests/gate.toml"]))
}

#[test]
fn a_play_becomes_a_fixture_that_runs_the_same_way() {
    let temp = project();
    let played = record(temp.path(), "n\nwait\ny\nunlock\n\npurring\nasleep\n");
    played.assert_success();
    played.assert_stderr_contains("recorded tests/gate.toml");
    assert_eq!(
        fs::read_to_string(temp.path().join("tests/gate.toml")).expect("fixture"),
        concat!(
            "[dialogue]\n",
            "scene = \"arrival\"\n",
            "choices = [\"wait\", \"unlock\"]\n",
            "\n",
            "[conditions]\n",
            "\"has_key(player)\" = [false, true]\n",
            "\"mood(dog)\" = { enum = \"asleep\" }\n",
            "\n",
            "[effects]\n",
            "auto_ack_blocking = true\n",
        )
    );
    let run = run_fixture(temp.path());
    run.assert_success().assert_stderr("");
    run.assert_stdout_contains("Slipped past.");
}

#[test]
fn a_fixture_is_asked_about_only_what_it_leaves_out() {
    let temp = project();
    let fixture = write_file(
        temp.path(),
        "tests/gate.toml",
        concat!(
            "# The impatient path.\n",
            "[dialogue]\n",
            "scene = \"arrival\"\n",
            "choices = [\"wait\", \"climb\"]\n",
            "\n",
            "[conditions]\n",
            "\"has_key(player)\" = true # found it earlier\n",
            "\n",
            "[effects]\n",
            "auto_ack_blocking = true\n",
        ),
    );
    let broken = run_fixture(temp.path());
    broken.assert_failure();
    broken.assert_stderr_contains("the fixture lists `climb`, which the dialogue doesn't have");
    broken.assert_stderr_contains("recite play --record tests/gate.toml");

    let repaired = record(temp.path(), "unlock\nawake\n");
    repaired.assert_success();
    repaired.assert_stdout_contains("choose     wait");
    repaired.assert_stderr_contains("tests/gate.toml lists climb, which the scene never reaches");
    assert_eq!(
        fs::read_to_string(&fixture).expect("fixture"),
        concat!(
            "# The impatient path.\n",
            "[dialogue]\n",
            "scene = \"arrival\"\n",
            "choices = [\"wait\", \"unlock\"]\n",
            "\n",
            "[conditions]\n",
            "\"has_key(player)\" = true # found it earlier\n",
            "\"mood(dog)\" = { enum = \"awake\" }\n",
            "\n",
            "[effects]\n",
            "auto_ack_blocking = true\n",
        )
    );
    run_fixture(temp.path()).assert_success().assert_stderr("");

    let settled = fs::read_to_string(&fixture).expect("fixture");
    record(temp.path(), "").assert_success();
    assert_eq!(fs::read_to_string(&fixture).expect("fixture"), settled);
}

#[test]
fn a_play_that_stops_early_leaves_the_fixture_alone() {
    let temp = project();
    let fixture = write_file(
        temp.path(),
        "tests/gate.toml",
        "[choices]\ngate = \"wait\"\n",
    );
    let before = fs::read_to_string(&fixture).expect("fixture");
    let stopped = record(temp.path(), "n\n");
    stopped.assert_failure();
    stopped.assert_stderr_contains("tests/gate.toml was not written");
    assert_eq!(fs::read_to_string(&fixture).expect("fixture"), before);
}
