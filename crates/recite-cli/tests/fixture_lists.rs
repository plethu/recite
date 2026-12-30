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

#[test]
fn reactive_harbour_covers_the_scene_and_tracks_recording_in_both_languages() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/realistic/reactive-harbour");
    let temp = TempDir::new().expect("tempdir");
    copy_dir(&fixture, temp.path());
    let cli = |args: &[&str]| run(recite().current_dir(temp.path()).args(args));
    let json = |args: &[&str]| {
        let output = cli(args);
        output.assert_success();
        serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("CLI JSON")
    };

    cli(&["compile"]).assert_success();
    cli(&["catalog", "status", "--check"]).assert_success();
    let coverage = json(&["coverage", "--format", "json"]);
    assert_eq!(coverage["complete"], true);
    assert_eq!(coverage["diagnostics"], serde_json::json!([]));
    for (kind, minimum) in [("blocks", 5), ("lines", 12), ("choices", 4), ("arms", 11)] {
        let counts = &coverage["counts"][kind];
        assert!(counts["total"].as_u64().expect("total") >= minimum);
        assert_eq!(counts["visited"], counts["total"], "coverage of {kind}");
    }
    let runs: Vec<_> = coverage["runs"]
        .as_array()
        .expect("coverage runs")
        .iter()
        .map(|run| {
            assert_eq!(run["outcome"], "completed", "{run}");
            run["fixture"].as_str().expect("fixture path")
        })
        .collect();
    assert_eq!(
        runs,
        [
            "tests/returned-fr.toml",
            "tests/searching.toml",
            "tests/unassigned.toml"
        ]
    );

    for (path, greeting, expected_lines, seal_availability, seal_text) in [
        (
            "tests/searching.toml",
            "Mind the step. The sea took the last one.",
            &[
                "gate_greeting",
                "fresh_rope",
                "ives_interjection",
                "lantern_search",
                "seal_notice",
                "knot_passed",
                "seal_answer",
                "tide_answer",
                "tide_answer",
            ][..],
            &[true, true, false, false, false][..],
            "Whose seal is that on the gate?",
        ),
        (
            "tests/returned-fr.toml",
            "Attention à la marche. La mer a emporté la dernière.",
            &["gate_greeting", "lantern_returned", "knot_failed"][..],
            &[false, false][..],
            "À qui est ce sceau sur la grille ?",
        ),
    ] {
        let trace = json(&["trace", "--fixture", path]);
        let events = trace["events"].as_array().expect("trace events");
        let lines: Vec<_> = events
            .iter()
            .filter_map(|event| event.get("line"))
            .collect();
        assert_eq!(lines[0]["text"], greeting);
        assert_eq!(
            lines
                .iter()
                .map(|line| line["id"].as_str().expect("line ID"))
                .collect::<Vec<_>>(),
            expected_lines
        );
        let availability: Vec<_> = events
            .iter()
            .filter_map(|event| event["prompt"]["choices"].as_array())
            .map(|choices| {
                let seal = choices
                    .iter()
                    .find(|choice| choice["id"] == "ask_seal")
                    .expect("the seal choice stays visible");
                assert_eq!(seal["text"], seal_text);
                seal["is_available"].as_bool().expect("availability")
            })
            .collect();
        assert_eq!(availability, seal_availability);

        let effects: Vec<_> = events
            .iter()
            .filter_map(|event| event.get("effect"))
            .collect();
        assert_eq!(effects[0]["function"], "try_harbour_knot");
        assert_eq!(effects[0]["args"][0]["value"], 4);
        if path == "tests/searching.toml" {
            assert_eq!(effects.len(), 2);
            assert_eq!(effects[1]["function"], "remember_topic");
            assert_eq!(effects[1]["args"][0]["value"], "seal");
        } else {
            assert_eq!(effects.len(), 1);
        }
        assert!(effects.iter().all(|effect| effect["mode"] == "blocking"));
        assert_eq!(events.last().expect("final event")["type"], "end");
    }

    let source = json(&["recording", "status", "--format", "json"]);
    assert!(source["locale"].is_null());
    assert_eq!(
        source["counts"],
        serde_json::json!({"recorded": 1, "to_record": 10, "unvoiced": 1})
    );
    let french = json(&["recording", "status", "--locale", "fr", "--format", "json"]);
    assert_eq!(french["locale"], "fr");
    assert_eq!(
        french["counts"],
        serde_json::json!({"to_record": 11, "unvoiced": 1})
    );
    assert!(temp.path().join("audio/gate_greeting.wav").is_file());
}
