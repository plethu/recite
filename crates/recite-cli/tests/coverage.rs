#![cfg(test)]

use std::path::Path;
use std::process::Output;

use serde_json::Value;
use tempfile::TempDir;

use crate::support;
use support::*;

/// A branched scene that loops back to its start, with host conditions and a blocking effect.
const SCENE: &str = concat!(
    ":: start default\n",
    "> @gate\n",
    "  The gate is shut.\n",
    "  ? requires=(has_key(player)) @unlock\n",
    "    Unlock it.\n",
    "    -> yard\n",
    "  ? @wait\n",
    "    Wait.\n",
    "    -> start\n",
    "  ? @leave\n",
    "    Leave.\n",
    "    -> END\n",
    ":: yard\n",
    "! blocking open_gate(main)\n",
    ":if guard_awake(yard)\n",
    "  > @caught\n",
    "    Caught.\n",
    ":else\n",
    "  > @slipped\n",
    "    Slipped past.\n",
    "-> END\n",
);

const UNLOCK: &str = concat!(
    "[dialogue]\n",
    "choices = [\"unlock\"]\n",
    "\n",
    "[conditions]\n",
    "\"has_key(player)\" = true\n",
    "\n",
    "[effects]\n",
    "auto_ack_blocking = true\n",
);

/// More waits than the 40 steps these reports are limited to.
fn waits() -> String {
    format!(
        "[dialogue]\nchoices = [{}]\n\n[conditions]\n\"has_key(player)\" = false\n",
        "\"wait\", ".repeat(40)
    )
}

fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(temp.path(), "gate.recite", SCENE);
    compile_project_asset(temp.path(), &source, "gate.recitec", None);
    write_file(temp.path(), "unlock.toml", UNLOCK);
    write_file(temp.path(), "wait.toml", &waits());
    temp
}

fn coverage(root: &Path, args: &[&str]) -> Output {
    run(recite()
        .current_dir(root)
        .args([
            "coverage",
            "gate.recitec",
            "--block",
            "start",
            "--max-steps",
            "40",
        ])
        .args(args))
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("coverage is JSON")
}

fn state<'a>(report: &'a Value, kind: &str, key: &str) -> &'a str {
    report["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|item| item["kind"] == kind && item["key"] == key)
        .and_then(|item| item["state"].as_str())
        .expect("item state")
}

#[test]
fn json_report_is_identical_across_runs_and_partial_when_a_run_loops() {
    let temp = project();
    let args = [
        "--fixture",
        "unlock.toml",
        "--fixture",
        "wait.toml",
        "--format",
        "json",
    ];

    let first = coverage(temp.path(), &args);
    first.assert_success().assert_stderr("");
    let second = coverage(temp.path(), &args);
    assert_eq!(first.stdout, second.stdout);

    let report = json(&first);
    assert_eq!(report["version"], "coverage/1");
    assert_eq!(report["complete"], false);
    assert_eq!(report["runs"][0]["outcome"], "failed");
    assert_eq!(report["runs"][0]["failure"]["kind"], "missing_condition");
    assert_eq!(report["runs"][0]["failure"]["query"], "guard_awake(yard)");
    assert_eq!(report["runs"][1]["outcome"], "stopped_at_limit");
    assert_eq!(report["runs"][1]["limit"], 40);
    assert_eq!(report["identity"]["entry_block"], "start");
    assert_eq!(report["identity"]["fixtures"][1]["path"], "wait.toml");
    assert_eq!(report["arm_keys"], "source_location");

    assert_eq!(state(&report, "block", "yard"), "visited");
    assert_eq!(state(&report, "choice", "unlock"), "visited");
    assert_eq!(state(&report, "choice", "wait"), "visited");
    assert_eq!(state(&report, "choice", "leave"), "offered_only");
    assert_eq!(state(&report, "line", "slipped"), "unobserved");
    assert_eq!(state(&report, "arm", "gate.recite:15:1#else"), "unobserved");
    assert!(
        report["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|item| item["reachable"] == true)
    );
    assert_eq!(report["diagnostics"], serde_json::json!([]));
}

#[test]
fn a_reply_per_visit_runs_a_looping_scene_to_its_end() {
    let temp = project();
    write_file(
        temp.path(),
        "pace.toml",
        "[conditions]\n\"has_key(player)\" = false\n[dialogue]\nchoices = [\"wait\", \"wait\", \"leave\"]\n",
    );
    write_file(
        temp.path(),
        "short.toml",
        "[conditions]\n\"has_key(player)\" = false\n[dialogue]\nchoices = [\"wait\"]\n",
    );

    let output = coverage(
        temp.path(),
        &[
            "--fixture",
            "pace.toml",
            "--fixture",
            "short.toml",
            "--format",
            "json",
        ],
    );
    output.assert_success();
    let report = json(&output);
    assert_eq!(report["runs"][0]["outcome"], "completed");
    assert_eq!(state(&report, "choice", "leave"), "visited");
    assert_eq!(report["runs"][1]["outcome"], "failed");
    assert_eq!(
        report["runs"][1]["failure"],
        serde_json::json!({
            "kind": "replies_used_up",
            "prompt": {
                "file": "gate.recite",
                "line": 2,
                "choices": ["unlock", "wait", "leave"],
            },
            "listed": 1,
        })
    );

    let text = coverage(temp.path(), &["--fixture", "short.toml"]);
    assert!(
        stdout(&text).contains(
            "short.toml: at gate.recite:2 the next reply should be one of `unlock`, `wait`, \
             `leave`; the prompt was reached again, but the fixture lists only 1 reply for it"
        ),
        "{}",
        stdout(&text)
    );
}

#[test]
fn adding_the_missing_value_changes_coverage_and_meets_the_requirement() {
    let temp = project();
    write_file(
        temp.path(),
        "coverage.toml",
        "lines = [\"slipped\"]\narms = [\"gate.recite:15:1#else\"]\n",
    );
    let args = [
        "--fixture",
        "unlock.toml",
        "--require",
        "coverage.toml",
        "--format",
        "json",
    ];

    let missing = coverage(temp.path(), &args);
    assert_diagnostic_failure(&missing);
    let report = json(&missing);
    let unmet = report["unmet"].as_array().expect("unmet");
    assert_eq!(unmet.len(), 2);
    assert_eq!(unmet[0]["kind"], "line");
    assert_eq!(unmet[0]["key"], "slipped");
    assert_eq!(unmet[0]["reason"], "unobserved");
    assert_eq!(unmet[0]["entered_block_by"][0], "unlock.toml");

    write_file(
        temp.path(),
        "unlock.toml",
        &UNLOCK.replace(
            "\"has_key(player)\" = true\n",
            "\"has_key(player)\" = true\n\"guard_awake(yard)\" = false\n",
        ),
    );
    let met = coverage(temp.path(), &args);
    met.assert_success().assert_stderr("");
    let report = json(&met);
    assert_eq!(report["complete"], true);
    assert_eq!(state(&report, "line", "slipped"), "visited");
    assert_eq!(report["unmet"], serde_json::json!([]));
    assert_ne!(
        report["identity"]["fixtures"][0]["fingerprint"],
        json(&missing)["identity"]["fixtures"][0]["fingerprint"]
    );
}

#[test]
fn text_report_lists_runs_counts_and_what_the_fixtures_missed() {
    let temp = project();
    write_file(
        temp.path(),
        "coverage.toml",
        "choices = [\"leave\", \"knock\"]\n",
    );

    let output = coverage(
        temp.path(),
        &["--fixture", "wait.toml", "--require", "coverage.toml"],
    );

    assert_diagnostic_failure(&output);
    assert_eq!(
        stdout(&output),
        concat!(
            "gate.recitec from 1 fixture, starting at start\n",
            "  wait.toml: stopped at the limit of 40 steps\n",
            "partial: not every run reached the end of the scene\n",
            "blocks: 1 of 2 entered\n",
            "lines: 1 of 3 delivered\n",
            "choices: 1 of 3 selected, 2 more offered\n",
            "branch arms: 0 of 2 taken; arms are named by source location and move when the ",
            "source above them changes\n",
            "\n",
            "not reached by these fixtures:\n",
            "  block yard at gate.recite:13:1\n",
            "  choice @unlock at gate.recite:4:3, offered but not selected\n",
            "  choice @leave at gate.recite:10:3, offered but not selected\n",
            "  arm gate.recite:15:1#then at gate.recite:15:1\n",
            "  line @caught at gate.recite:16:3\n",
            "  arm gate.recite:15:1#else at gate.recite:15:1\n",
            "  line @slipped at gate.recite:19:3\n",
            "\n",
            "required but not visited:\n",
            "  choice @leave; extend wait.toml, which reached its block\n",
            "  choice @knock is not in the compiled dialogue\n",
        )
    );
}

#[test]
fn requirements_must_be_valid_toml_with_known_sections() {
    let temp = project();
    write_file(temp.path(), "coverage.toml", "percent = 80\n");

    let output = coverage(
        temp.path(),
        &["--fixture", "wait.toml", "--require", "coverage.toml"],
    );

    output.assert_failure();
    output.assert_stderr_contains("failed to parse coverage requirements coverage.toml");
}

#[test]
fn without_fixture_flags_the_project_fixture_globs_are_run() {
    let temp = project();
    let none = coverage(temp.path(), &["--format", "json"]);
    none.assert_failure();
    none.assert_stderr_contains("pass --fixture, or select fixtures with [discovery].fixtures");

    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[discovery]\nfixtures = [\"*.toml\"]\n",
    );
    let output = coverage(temp.path(), &["--format", "json"]);
    output.assert_success().assert_stderr("");
    let fixtures = json(&output)["identity"]["fixtures"]
        .as_array()
        .expect("fixtures")
        .iter()
        .map(|fixture| fixture["path"].as_str().expect("path").to_owned())
        .collect::<Vec<_>>();
    assert_eq!(fixtures, ["unlock.toml", "wait.toml"]);
}

fn starter() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).args(["new", "story"])).assert_success();
    let project = temp.path().join("story");
    (temp, project)
}

#[test]
fn inside_a_project_coverage_reports_each_scene_without_an_asset() {
    let (_temp, project) = starter();
    let single = run(recite().current_dir(&project).arg("coverage"));
    single.assert_success();
    single.assert_stdout_contains("build/main.recitec from 1 fixture, starting at start");
    single.assert_stdout_contains("lines: 2 of 2 delivered");

    // A fixture that names no scene runs once when every scene starts at the same block.
    let manifest = project.join("recite.project.toml");
    let text = std::fs::read_to_string(&manifest).expect("manifest");
    let fixture = project.join("tests/start.toml");
    let named = std::fs::read_to_string(&fixture).expect("fixture");
    std::fs::write(
        &manifest,
        format!(
            "{text}\n[[scenes]]\nid = \"again\"\nasset = \"build/main.recitec\"\nblock = \"start\"\nparticipants = [\"innkeeper\"]\n"
        ),
    )
    .expect("a scene sharing the start block");
    std::fs::write(&fixture, named.replace("scene = \"start\"\n", "")).expect("unnamed");
    let shared = run(recite().current_dir(&project).arg("coverage"));
    shared.assert_success();
    shared.assert_stderr_not_contains("names no scene");
    std::fs::write(&manifest, &text).expect("restored manifest");
    std::fs::write(&fixture, &named).expect("restored fixture");

    // A second scene starts the same asset elsewhere; both are reported, one after the other.
    std::fs::write(
        &manifest,
        format!(
            "{text}\n[[scenes]]\nid = \"supper\"\nasset = \"build/main.recitec\"\nblock = \"serve_stew\"\nparticipants = [\"innkeeper\"]\n"
        ),
    )
    .expect("second scene");
    // The starter fixture names its scene, so it runs only there.
    let both = run(recite().current_dir(&project).arg("coverage"));
    both.assert_success();
    both.assert_stdout_contains("build/main.recitec from 1 fixture, starting at start");
    both.assert_stdout_contains("build/main.recitec from 0 fixtures, starting at serve_stew");
    both.assert_stderr("");

    // A fixture that names no scene runs from each, with a warning.
    std::fs::write(&fixture, named.replace("scene = \"start\"\n", "")).expect("unnamed");
    let unnamed = run(recite().current_dir(&project).arg("coverage"));
    unnamed.assert_success();
    unnamed.assert_stdout_contains("from 1 fixture, starting at serve_stew");
    unnamed.assert_stdout_contains("the scene ended before the fixture used `order_stew`");
    unnamed.assert_stderr_contains("tests/start.toml names no scene");

    std::fs::write(
        &fixture,
        named.replace("scene = \"start\"", "scene = \"harbour\""),
    )
    .expect("unknown");
    let unknown = run(recite().current_dir(&project).arg("coverage"));
    unknown.assert_failure();
    unknown
        .assert_stderr_contains("names scene harbour, which recite.project.toml doesn't declare");
    std::fs::write(&fixture, &named).expect("restored");

    for args in [["--format", "json"], ["--block", "start"]] {
        let refused = run(recite().current_dir(&project).arg("coverage").args(args));
        refused.assert_failure();
        refused.assert_stderr_contains("pass one scene's compiled asset");
    }
    // An explicit asset still reports just that asset.
    run(recite().current_dir(&project).args([
        "coverage",
        "build/main.recitec",
        "--block",
        "serve_stew",
    ]))
    .assert_success();
}

#[test]
fn outside_a_project_coverage_still_needs_an_asset() {
    let temp = TempDir::new().expect("tempdir");
    let refused = run(recite().current_dir(temp.path()).arg("coverage"));
    refused.assert_failure();
    refused.assert_stderr_contains("pass a compiled asset");
}
