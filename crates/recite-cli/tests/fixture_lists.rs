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

const DIALOGUE: &str = "[dialogue]\nchoices = [\"ask_mill\", \"ask_orla\", \"leave\"]\n";

#[test]
fn the_testing_guide_hub_runs_to_its_end_with_one_entry_per_check() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(temp.path(), "hub.recite", HUB);
    let asset = compile_project_asset(temp.path(), &source, "hub.recitec", None);
    let fixture = write_file(
        temp.path(),
        "hub.toml",
        &format!("{DIALOGUE}\n[conditions]\n\"asked(mill)\" = [false, true, true]\n"),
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
        &format!("{DIALOGUE}\n[conditions]\n\"asked(mill)\" = [false, true]\n"),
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
    assert_eq!(error["code"], "fixture_condition_values_used_up");
    assert_eq!(error["path"]["value"], fixture.to_string_lossy().as_ref());
    assert_eq!(
        error["details"],
        serde_json::json!({"type": "fixture_condition_values_used_up", "query": "asked(mill)", "listed": 2})
    );
}

#[test]
fn visit_history_fixture_plays_the_full_hub() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let source = fixtures.join("recite/valid/visit_history.recite");
    let schema = fixtures.join("schema/valid/visit_history.json");
    let fixture = fixtures.join("realistic/visit-history/full-hub.toml");
    assert!(fixture.is_file(), "missing visit-history fixture");
    let temp = TempDir::new().expect("tempdir");
    let asset = compile_project_asset(temp.path(), &source, "harbour.recitec", Some(&schema));
    let output = recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("harbour_desk")
        .arg("--fixture")
        .arg(&fixture)
        .assert_success();
    let trace: serde_json::Value = serde_json::from_slice(&output.stdout).expect("trace JSON");
    let events = trace["events"].as_array().expect("trace events");
    let lines: Vec<_> = events
        .iter()
        .filter_map(|event| event["line"]["id"].as_str())
        .collect();
    assert_eq!(
        lines,
        [
            "harbour_first",
            "chart_answer",
            "beacon_answer",
            "crossing_answer",
            "harbour_return",
            "crossing_answer",
        ]
    );
    let prompts: Vec<_> = events
        .iter()
        .filter_map(|event| event["prompt"]["choices"].as_array())
        .map(|choices| {
            choices
                .iter()
                .map(|choice| {
                    (
                        choice["id"].as_str().expect("choice ID"),
                        choice["is_available"].as_bool().expect("availability"),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let locked = vec![
        ("ask_beacon", false),
        ("ask_crossing", true),
        ("return_to_desk", true),
        ("leave_desk", true),
    ];
    assert_eq!(
        prompts,
        [
            vec![("ask_chart", true), ("skip_chart", true)],
            vec![
                ("ask_beacon", true),
                ("ask_crossing", true),
                ("return_to_desk", true),
                ("leave_desk", true),
            ],
            locked.clone(),
            locked.clone(),
            locked.clone(),
            locked,
        ]
    );
    let effects: Vec<_> = events
        .iter()
        .filter_map(|event| event["effect"]["function"].as_str())
        .collect();
    assert_eq!(
        effects,
        [
            "record_desk_visit",
            "remember_topic",
            "remember_topic",
            "record_desk_visit"
        ]
    );
    assert_eq!(events.last().expect("final event")["type"], "end");
}
