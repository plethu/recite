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
    record_with(root, &["--record", "tests/gate.toml"], answers)
}

fn record_with(folder: &Path, args: &[&str], answers: &str) -> Output {
    let mut child = recite()
        .current_dir(folder)
        .args(["play", "--ui", "plain"])
        .args(args)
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
    stopped.assert_stderr_contains("tests/gate.toml wasn't written");
    assert_eq!(fs::read_to_string(&fixture).expect("fixture"), before);
}

#[test]
fn a_keyed_fixture_that_loops_is_finished_as_the_upgrade_says() {
    let temp = project();
    let fixture = write_file(
        temp.path(),
        "tests/gate.toml",
        concat!(
            "[dialogue]\nscene = \"arrival\"\n\n",
            "[conditions]\n\"has_key(player)\" = true\n\n",
            "[choices]\ngate = \"wait\"\n",
        ),
    );
    let upgrade = run(recite()
        .current_dir(temp.path())
        .args(["project", "upgrade"]));
    upgrade.assert_stderr_contains("Run `recite play --record tests/gate.toml` to finish it");

    record(temp.path(), "unlock\n\nasleep\n").assert_success();
    assert_eq!(
        fs::read_to_string(&fixture).expect("fixture"),
        concat!(
            "[dialogue]\nscene = \"arrival\"\nchoices = [\"wait\", \"unlock\"]\n\n",
            "[conditions]\n\"has_key(player)\" = true\n",
            "\"mood(dog)\" = { enum = \"asleep\" }\n\n",
            "[effects]\nauto_ack_blocking = true\n",
        )
    );
}

#[test]
fn a_play_without_prompts_leaves_no_replies_behind() {
    let temp = project();
    write_project_manifest(
        temp.path(),
        concat!(
            "[discovery]\nfixtures = [\"tests/*.toml\"]\n\n",
            "[[scenes]]\nid = \"yard\"\nasset = \"build/gate.recitec\"\nblock = \"yard\"\n",
            "participants = [\"guard\"]\n",
        ),
    );
    let fixture = write_file(
        temp.path(),
        "tests/gate.toml",
        concat!(
            "[dialogue]\nscene = \"yard\"\nchoices = [\"wait\"]\n\n",
            "[conditions]\n\"mood(dog)\" = { enum = \"awake\" }\n\n",
            "[effects]\nauto_ack_blocking = true\n",
        ),
    );
    let played = record(temp.path(), "");
    played.assert_success();
    played.assert_stderr_contains("tests/gate.toml lists wait, which the scene never reaches");
    assert_eq!(
        fs::read_to_string(&fixture).expect("fixture"),
        concat!(
            "[dialogue]\nscene = \"yard\"\n\n",
            "[conditions]\n\"mood(dog)\" = { enum = \"awake\" }\n\n",
            "[effects]\nauto_ack_blocking = true\n",
        )
    );
}

#[test]
fn a_scene_keeps_its_replies_when_another_block_is_played() {
    let temp = project();
    let fixture = write_file(
        temp.path(),
        "tests/gate.toml",
        "[dialogue]\nscene = \"arrival\"\nchoices = [\"wait\"]\n",
    );
    let before = fs::read_to_string(&fixture).expect("fixture");
    run(recite().current_dir(temp.path()).arg("compile")).assert_success();
    for target in [".", "build/gate.recitec"] {
        let args = [target, "--block", "yard", "--record", "tests/gate.toml"];
        let refused = record_with(temp.path(), &args, "\nasleep\n");
        refused.assert_failure();
        refused.assert_stderr_contains(
            "tests/gate.toml is for scene arrival, which doesn't start at block yard",
        );
        refused.assert_stdout("");
        assert_eq!(fs::read_to_string(&fixture).expect("fixture"), before);

        let args = [target, "--block", "gate", "--record", "tests/gate.toml"];
        record_with(temp.path(), &args, "y\ny\nunlock\n\nasleep\n").assert_success();
        let recorded = fs::read_to_string(&fixture).expect("fixture");
        assert!(
            recorded
                .starts_with("[dialogue]\nscene = \"arrival\"\nchoices = [\"wait\", \"unlock\"]\n"),
            "{recorded}"
        );
        fs::write(&fixture, &before).expect("fixture");
    }

    write_project_manifest(
        temp.path(),
        &format!(
            "{MANIFEST}\n[[scenes]]\nid = \"yard\"\nasset = \"build/gate.recitec\"\nblock = \"yard\"\nparticipants = [\"guard\"]\n"
        ),
    );
    let args = ["--block", "yard", "--record", "tests/gate.toml"];
    let refused = record_with(temp.path(), &args, "\nasleep\n");
    refused.assert_failure();
    refused.assert_stderr_contains("tests/gate.toml is for scene arrival");
    let args = ["--scene", "yard", "--record", "tests/gate.toml"];
    record_with(temp.path(), &args, "\nasleep\n").assert_success();
    let recorded = fs::read_to_string(&fixture).expect("fixture");
    assert!(
        recorded.starts_with("[dialogue]\nscene = \"yard\"\n\n"),
        "{recorded}"
    );
}

#[test]
fn a_fixture_is_played_in_its_own_project() {
    let temp = project();
    let elsewhere = TempDir::new().expect("tempdir");
    let fixture = temp.path().join("tests/gate.toml");
    let args = ["--record", fixture.to_str().expect("UTF-8 path")];
    record_with(elsewhere.path(), &args, "y\nunlock\n\nasleep\n").assert_success();
    let recorded = fs::read_to_string(&fixture).expect("fixture");
    assert!(recorded.contains("scene = \"arrival\""), "{recorded}");
}

#[test]
fn a_fixture_keeps_its_line_endings_and_byte_order_mark() {
    let temp = project();
    let fixture = write_file(
        temp.path(),
        "tests/gate.toml",
        concat!(
            "\u{feff}# Waits.\r\n[dialogue]\r\nscene = \"arrival\"\r\n\r\n",
            "[conditions]\r\n\"has_key(player)\" = true\r\n",
        ),
    );
    record(temp.path(), "unlock\n\nasleep\n").assert_success();
    assert_eq!(
        fs::read_to_string(&fixture).expect("fixture"),
        concat!(
            "\u{feff}# Waits.\r\n[dialogue]\r\nscene = \"arrival\"\r\nchoices = [\"unlock\"]\r\n\r\n",
            "[conditions]\r\n\"has_key(player)\" = true\r\n",
            "\"mood(dog)\" = { enum = \"asleep\" }\r\n\r\n",
            "[effects]\r\nauto_ack_blocking = true\r\n",
        )
    );
}
