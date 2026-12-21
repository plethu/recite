#![cfg(test)]

use tempfile::TempDir;

use crate::support;
use support::*;
#[path = "runtime/interpolation.rs"]
mod interpolation;

use std::io::Write;
use std::process::Stdio;

#[test]
fn run_and_trace_execute_fixture_choices_conditions_and_effect_acknowledgement() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "dialogue.recite",
        concat!(
            ":: start default speaker=hazel\n",
            "> @h3nt0d7\n",
            "  Welcome.\n",
            "  ? requires=(trusts(player)) @rkj778k\n",
            "    Help.\n",
            "    -> help\n",
            "  ? @wdpx2ys\n",
            "    Leave.\n",
            "    -> leave\n",
            ":: help\n",
            "! blocking grant_item(map)\n",
            ":if has_bonus(player)\n",
            "  > @bonus\n",
            "    Bonus.\n",
            ":else\n",
            "  > @ntz2ny0\n",
            "    Helped.\n",
            "! deferred finish(help)\n",
            "-> END\n",
            ":: leave\n",
            "> @left\n",
            "  Left.\n",
            "-> END\n",
        ),
    );
    let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", None);
    let fixture = write_file(
        temp.path(),
        "fixture.toml",
        r#"[dialogue]
choices = ["rkj778k"]

[conditions]
"trusts(player)" = true
"has_bonus(player)" = false

[effects]
auto_ack_blocking = true
"#,
    );

    let run_output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    run_output.assert_success().assert_stderr("");
    run_output.assert_stdout_contains("Welcome.  h3nt0d7");
    run_output.assert_stdout_contains("trusts(player)  true");
    run_output.assert_run_selected("rkj778k");
    run_output.assert_stdout_contains("grant_item(map)  blocking");
    run_output.assert_stdout_contains(", acknowledged");
    run_output.assert_stdout_contains("has_bonus(player)  false");
    run_output.assert_stdout_contains("Helped.  ntz2ny0");
    run_output.assert_stdout_contains("deferred   ");
    run_output.assert_stdout_contains("finish(help)");

    let index_fixture = write_file(
        temp.path(),
        "fixture-index.toml",
        r#"[conditions]
"trusts(player)" = true
"has_bonus(player)" = false

[choices]
start = 1

[effects]
auto_ack_blocking = true
"#,
    );
    let index_output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&index_fixture));
    index_output
        .assert_success()
        .assert_stderr_contains("fixture-index.toml uses the old [choices] table");
    index_output.assert_run_selected("rkj778k");
    index_output.assert_stdout_contains("Helped.  ntz2ny0");

    let trace_output = run(recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    trace_output.assert_success().assert_stderr("");
    let second_trace_output = run(recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    second_trace_output.assert_success().assert_stderr("");
    assert_eq!(
        trace_output.stdout, second_trace_output.stdout,
        "trace output must be byte-stable for identical asset and fixture inputs"
    );
    let trace: serde_json::Value =
        serde_json::from_slice(&trace_output.stdout).expect("trace is JSON");
    assert_eq!(trace["block"], "start");
    assert_eq!(trace["final_deferred_effects"][0]["function"], "finish");

    let events = trace["events"].as_array().expect("events array");
    assert!(events.iter().any(|event| {
        event["type"] == "condition"
            && event["condition"]["query"] == "trusts(player)"
            && event["condition"]["result"] == true
    }));
    assert!(events.iter().any(|event| {
        event["type"] == "condition"
            && event["condition"]["query"] == "has_bonus(player)"
            && event["condition"]["result"] == false
    }));
    assert!(events.iter().any(|event| {
        event["type"] == "line"
            && event["line"]["id"] == "ntz2ny0"
            && event["line"]["text"] == "Helped."
    }));
    assert!(events.iter().any(|event| {
        event["type"] == "prompt"
            && event["prompt"]["identity"]["fixture_keys"]
                .as_array()
                .expect("fixture keys")
                .iter()
                .any(|key| key == "h3nt0d7")
            && event["prompt"]["choices"]
                .as_array()
                .expect("prompt choices")
                .iter()
                .any(|choice| choice["id"] == "rkj778k" && choice["is_available"] == true)
    }));
    assert!(events.iter().any(|event| {
        event["type"] == "choice_selected"
            && event["prompt"]["line"] == "h3nt0d7"
            && event["choice"] == "rkj778k"
    }));
    assert!(events.iter().any(|event| {
        event["type"] == "effect"
            && event["effect"]["mode"] == "blocking"
            && event["effect"]["function"] == "grant_item"
    }));
    assert!(
        events
            .iter()
            .any(|event| { event["type"] == "acknowledgement" && event["result"] == "completed" })
    );
}

#[test]
fn run_reports_fixture_and_blocking_acknowledgement_failures() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "dialogue.recite",
        concat!(
            ":: start default speaker=hazel\n",
            "> @h7btn6w\n",
            "  Welcome.\n",
            "  ? @kg216b7\n",
            "    Help.\n",
            "    -> help\n",
            ":: help\n",
            "! blocking grant_item(map)\n",
            "-> END\n",
        ),
    );
    let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", None);
    let no_ack_fixture = write_file(
        temp.path(),
        "no-ack.toml",
        r#"[dialogue]
choices = ["kg216b7"]
"#,
    );

    let output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&no_ack_fixture));
    output.assert_failure();
    output.assert_stderr_contains("auto_ack_blocking = true");

    let unknown_field_fixture = write_file(
        temp.path(),
        "unknown-field.toml",
        r#"[dialogue]
choices = ["kg216b7"]

[effects]
auto_ack_blocking = true
surprise = true
"#,
    );
    let output = run(recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&unknown_field_fixture));
    output.assert_failure();
    output.assert_stderr_contains("unknown field");
}

#[test]
fn trace_preserves_typed_literal_availability_reason_args() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "dialogue.recite",
        concat!(
            ":: start default\n",
            "> @h0hekng\n",
            "  Welcome.\n",
            "  ? requires=(can_answer()) @answer\n",
            "    Answer.\n",
            "    -> END\n",
            "  ? @vs56zr5\n",
            "    Leave.\n",
            "    -> END\n",
        ),
    );
    let schema = write_file(
        temp.path(),
        "schema.json",
        r#"{
  "schema_version": 1,
  "types": {
    "mood": { "kind": "enum", "values": ["sad"] }
  },
  "registries": {
    "actor": { "values": ["hazel"] }
  },
  "speakers": {
    "rhea": {}
  },
  "conditions": {
    "can_answer": {
      "availability_reason": {
        "reason": "answer_blocked",
        "args": {
          "actor": "hazel",
          "speaker": "rhea",
          "mood": "sad",
          "count": 3,
          "weight": 1.5,
          "enabled": true
        }
      }
    }
  },
  "availability_reasons": {
    "answer_blocked": {
      "template": "{actor} {speaker} {mood} {count} {weight} {enabled}",
      "params": [
        { "name": "actor", "type": "registry:actor" },
        { "name": "speaker", "type": "speaker" },
        { "name": "mood", "type": "enum:mood" },
        { "name": "count", "type": "int" },
        { "name": "weight", "type": "float" },
        { "name": "enabled", "type": "bool" }
      ]
    }
  }
}"#,
    );
    let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", Some(&schema));
    let fixture = write_file(
        temp.path(),
        "fixture.toml",
        r#"[dialogue]
choices = ["vs56zr5"]

[conditions]
"can_answer()" = false

"#,
    );

    let trace_output = run(recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    trace_output.assert_success().assert_stderr("");
    let trace: serde_json::Value =
        serde_json::from_slice(&trace_output.stdout).expect("trace is JSON");
    let choices = trace["events"][1]["prompt"]["choices"]
        .as_array()
        .expect("prompt choices");
    let answer = choices
        .iter()
        .find(|choice| choice["id"] == "answer")
        .expect("answer choice");

    assert_eq!(
        answer["availability"]["reason_tree"]["value"]["args"],
        serde_json::json!([
            { "name": "actor", "value": { "type": "string", "value": "hazel" } },
            { "name": "count", "value": { "type": "integer", "value": 3 } },
            { "name": "enabled", "value": { "type": "boolean", "value": true } },
            { "name": "mood", "value": { "type": "string", "value": "sad" } },
            { "name": "speaker", "value": { "type": "string", "value": "rhea" } },
            { "name": "weight", "value": { "type": "float", "value": 1.5 } }
        ])
    );
    assert_eq!(
        answer["availability"]["reason_tree"]["value"]["text"],
        "hazel rhea sad 3 1.5 true"
    );
}

#[test]
fn run_trace_and_play_plain_execute_match_conditions() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "dialogue.recite",
        concat!(
            ":: start default\n",
            ":match thread_stage(thread)\n",
            "  :case tired\n",
            "    > @tired_line\n",
            "      Tired.\n",
            "      ? @rest\n",
            "        Rest.\n",
            "        -> END\n",
            "  :case _\n",
            "    > @fallback_line\n",
            "      Fallback.\n",
            "-> END\n",
        ),
    );
    let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", None);
    let fixture = write_file(
        temp.path(),
        "fixture.toml",
        r#"[dialogue]
choices = ["rest"]

[conditions]
"thread_stage(thread)" = { enum = "tired" }

"#,
    );

    let run_output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    run_output.assert_success().assert_stderr("");
    run_output.assert_stdout_contains("thread_stage(thread)  enum tired");
    run_output.assert_stdout_contains("Tired.  tired_line");
    run_output.assert_run_selected("rest");

    let trace_output = run(recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    trace_output.assert_success().assert_stderr("");
    let second_trace_output = run(recite()
        .arg("trace")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture));
    second_trace_output.assert_success().assert_stderr("");
    assert_eq!(trace_output.stdout, second_trace_output.stdout);
    let trace: serde_json::Value =
        serde_json::from_slice(&trace_output.stdout).expect("trace is JSON");
    let events = trace["events"].as_array().expect("events array");
    assert!(events.iter().any(|event| {
        event["type"] == "condition"
            && event["condition"]["query"] == "thread_stage(thread)"
            && event["condition"]["result"]["enum"] == "tired"
    }));
    assert!(events.iter().any(|event| {
        event["type"] == "prompt"
            && event["prompt"]["identity"]["line"] == "tired_line"
            && event["prompt"]["identity"]["fixture_keys"][0] == "tired_line"
    }));

    let missing_fixture = write_file(temp.path(), "missing.toml", "");
    let output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&missing_fixture));
    output.assert_failure();
    output.assert_stderr_contains("fixture is missing condition `thread_stage(thread)`");
    output.assert_stderr_not_contains("does not support");

    let mut child = recite()
        .arg("play")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--ui")
        .arg("plain")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn recite play");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"tired\nrest\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");

    output.assert_success().assert_stderr("");
    output.assert_stdout_contains("condition  thread_stage(thread)  tired");
    output.assert_stdout_contains("Tired.  tired_line");
    output.assert_stdout_contains("choose     rest");
}

#[test]
fn play_plain_accepts_piped_input_and_keeps_run_trace_stable() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "dialogue.recite",
        concat!(
            ":: start default\n",
            "> @spaamtv\n",
            "  Welcome.\n",
            "  ? requires=(trusts(player)) @c6c3pxx\n",
            "    Help.\n",
            "    -> help\n",
            "  ? @xag6ece\n",
            "    Leave.\n",
            "    -> END\n",
            ":: help\n",
            "! blocking grant_item(map)\n",
            "> @aqp0m89\n",
            "  Helped.\n",
            "! deferred finish(help)\n",
            "-> END\n",
        ),
    );
    let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", None);

    let mut child = recite()
        .arg("play")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--ui")
        .arg("plain")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn recite play");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"y\nc6c3pxx\n\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");

    output.assert_success().assert_stderr("");
    output.assert_stdout_contains("recite play  asset ");
    output.assert_stdout_contains("condition  trusts(player)  true");
    output.assert_stdout_contains("choose     c6c3pxx");
    output.assert_stdout_contains("  blocking");
    output.assert_stdout_contains("Enter to acknowledge >");
    output.assert_stdout_contains("Helped.  aqp0m89");
    output.assert_stdout_contains("deferred   ");
    assert_stdout_sequence(
        &output,
        [
            "recite play  asset ",
            "condition  trusts(player)  true",
            "Welcome.  spaamtv",
            "choose     c6c3pxx",
            "  blocking",
            "Enter to acknowledge >",
            "Helped.  aqp0m89",
            "end",
            "deferred   ",
        ],
    );

    let mut child = recite()
        .arg("play")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn recite play auto");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"n\nxag6ece\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");

    output.assert_success().assert_stderr("");
    output.assert_stdout_contains("condition  trusts(player)  false");
    output.assert_stdout_contains("choose     xag6ece");
    output.assert_stdout_contains("end");

    let output = run(recite()
        .arg("play")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--ui")
        .arg("tui"));
    output.assert_failure();
    output.assert_stderr_contains("use --ui plain");
}

fn assert_stdout_sequence<const N: usize>(output: &std::process::Output, snippets: [&str; N]) {
    let stdout = stdout(output);
    let mut cursor = 0;
    for snippet in snippets {
        let Some(offset) = stdout[cursor..].find(snippet) else {
            panic!("stdout did not contain {snippet:?} after byte {cursor}\nstdout:\n{stdout}");
        };
        cursor += offset + snippet.len();
    }
}

#[test]
fn play_ui_locale_config_falls_back_to_default_catalog_and_rejects_bad_locale() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "dialogue.recite",
        concat!(
            ":: start default\n",
            "> @dqqhcve\n",
            "  Welcome.\n",
            "  ? @g2mnzyz\n",
            "    Leave.\n",
            "    -> END\n",
        ),
    );
    let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", None);

    let fallback_config = write_file(
        temp.path(),
        "config-fallback.toml",
        r#"[ui]
locale = "en-GB"
"#,
    );
    let mut child = recite()
        .arg("play")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--ui")
        .arg("plain")
        .env("RECITE_CONFIG", &fallback_config)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn recite play");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"g2mnzyz\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");

    output.assert_success().assert_stderr("");
    output.assert_stdout_contains("Welcome.  dqqhcve");
    output.assert_stdout_contains("choose     g2mnzyz");

    let bad_config = write_file(
        temp.path(),
        "config-bad.toml",
        r#"[ui]
locale = "not a locale"
"#,
    );
    let output = run(recite()
        .arg("play")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--ui")
        .arg("plain")
        .env("RECITE_CONFIG", &bad_config));

    output.assert_failure();
    output.assert_stderr_contains("invalid [ui].locale");

    let fixture = write_file(
        temp.path(),
        "fixture.toml",
        r#"[dialogue]
choices = ["g2mnzyz"]
"#,
    );
    let output = run(recite()
        .arg("run")
        .arg(&asset)
        .arg("--block")
        .arg("start")
        .arg("--fixture")
        .arg(&fixture)
        .env("RECITE_CONFIG", &bad_config));

    output.assert_success().assert_stderr("");
    output.assert_run_selected("g2mnzyz");
}
