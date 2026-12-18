#![cfg(test)]

use tempfile::TempDir;

use crate::support;
use support::*;

/// The testing guide's hub: asking about the mill is once-only, so each visit checks `asked(mill)`.
const HUB: &str = concat!(
    ":: captain default\n",
    "> @captain_hub\n",
    "  What do you need?\n",
    "  ? requires=(not asked(mill)) @ask_mill\n",
    "    About the mill.\n",
    "    -> captain\n",
    "  ? @ask_orla\n",
    "    About Orla.\n",
    "    -> captain\n",
    "  ? @leave\n",
    "    Nothing.\n",
    "    -> END\n",
);

const CHOICES: &str = "[choices]\ncaptain_hub = [\"ask_mill\", \"ask_orla\", \"leave\"]\n";

#[test]
fn the_testing_guide_hub_runs_to_its_end_with_one_answer_per_ask() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(temp.path(), "hub.recite", HUB);
    let asset = compile_project_asset(temp.path(), &source, "hub.recitec", None);
    let fixture = write_file(
        temp.path(),
        "hub.toml",
        &format!("[conditions]\n\"asked(mill)\" = [false, true, true]\n\n{CHOICES}"),
    );

    let output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("captain")
        .arg("--fixture")
        .arg(&fixture));
    output.assert_success();
    output.assert_stdout_contains("end of the conversation");
}

#[test]
fn a_used_up_list_is_a_fixture_error_naming_the_query() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(temp.path(), "hub.recite", HUB);
    let asset = compile_project_asset(temp.path(), &source, "hub.recitec", None);
    let fixture = write_file(
        temp.path(),
        "short.toml",
        &format!("[conditions]\n\"asked(mill)\" = [false, true]\n\n{CHOICES}"),
    );

    let output = run(recite()
        .arg("trace")
        .arg("--format")
        .arg("structured")
        .arg(&asset)
        .arg("--block")
        .arg("captain")
        .arg("--fixture")
        .arg(&fixture));
    output.assert_failure().assert_exit_code(1);
    let records = records(&output);
    let error = &records.last().expect("an error record")["error"];
    assert_eq!(error["category"], "fixture");
    assert_eq!(error["code"], "fixture_condition_answers_used_up");
    assert_eq!(error["path"]["value"], fixture.to_string_lossy().as_ref());
    assert_eq!(
        error["details"],
        serde_json::json!({"type": "fixture_condition_answers_used_up", "query": "asked(mill)", "answers": 2})
    );
}
