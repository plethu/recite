use std::{fs, path::Path};

use recite_playground::Playground;
use serde_json::{Map, Value, json};

const SCENE: &str = include_str!("../../../fixtures/playground/shoulders/shoulders.recite");
const SCHEMA: &str = include_str!("../../../fixtures/playground/shoulders/schema.toml");
const SALT: &str = include_str!("../../../fixtures/playground/salt-water/salt-water.recite");
const SALT_SCHEMA: &str = include_str!("../../../fixtures/playground/salt-water/schema.toml");
const EMPTY_SCHEMA: &str = "schema_version = 1\n\n[producer]\nid = \"test\"\n";

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn output(json: Result<String, String>) -> TestResult<Value> {
    Ok(serde_json::from_str(&json?)?)
}

fn choices(prompt: &Value) -> Vec<(&str, bool)> {
    prompt["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|choice| {
            (
                choice["id"].as_str().unwrap_or_default(),
                choice["available"].as_bool().unwrap_or_default(),
            )
        })
        .collect()
}

/// The conditions the reader can set, as the page receives them.
fn listed(host: &Playground) -> TestResult<Vec<Value>> {
    Ok(serde_json::from_str(&host.conditions()?)?)
}

fn toggle(name: &str) -> Value {
    json!({ "name": name, "control": "toggle" })
}

fn level(name: &str, stat: &str) -> Value {
    json!({ "name": name, "control": "level", "stat": stat })
}

/// Advance past lines to the next prompt, effect or end, returning the lines' IDs on the way.
fn until_stop(host: &mut Playground, mut event: Value) -> TestResult<(Vec<String>, Value)> {
    let mut lines = Vec::new();
    while event["kind"] == "line" {
        lines.push(event["line"]["id"].as_str().unwrap_or_default().to_owned());
        event = output(host.advance())?;
    }
    Ok((lines, event))
}

#[test]
fn real_scene_compiles_and_choice_paths_are_runtime_owned() -> TestResult {
    let mut host = Playground::new();
    host.set_conditions(r#"{"kettle_full": true}"#)?;
    host.fill(r#"{"name": "Allie"}"#)?;
    let first = output(host.run(SCENE, SCHEMA))?;
    assert_eq!(first["line"]["speaker"], "angel");
    assert_eq!(first["line"]["text"], "Look who's still up.");
    output(host.advance())?;
    let hour = output(host.advance())?;
    assert_eq!(hour["line"]["text"], "It's two in the morning, Allie.");
    let (lines, prompt) = until_stop(&mut host, hour)?;
    assert_eq!(lines.len(), 7);
    assert_eq!(
        choices(&prompt),
        [("bed", true), ("kettle", true), ("kiss", false)]
    );

    let chosen = output(host.select("bed"))?;
    let (lines, end) = until_stop(&mut host, chosen)?;
    assert_eq!(lines, ["finished", "always", "always_here"]);
    assert_eq!(end["kind"], "end");
    assert_eq!(end["deferred_effects"], Value::Array(Vec::new()));

    let first = output(host.run(SCENE, SCHEMA))?;
    let (_, prompt) = until_stop(&mut host, first)?;
    assert_eq!(prompt["kind"], "prompt");
    let effect = output(host.select("kettle"))?;
    assert_eq!(effect["kind"], "effect");
    assert_eq!(effect["effect"]["function"], "play_sfx");
    assert_eq!(effect["effect"]["mode"], "immediate");
    let next = output(host.advance())?;
    let (lines, end) = until_stop(&mut host, next)?;
    assert_eq!(lines, ["spirit", "backups"]);
    let deferred = end["deferred_effects"]
        .as_array()
        .expect("deferred effects");
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0]["function"], "lose_sleep");
    assert_eq!(deferred[0]["args"][0]["value"], "3");
    Ok(())
}

#[test]
fn the_reader_sets_the_schemas_conditions() -> TestResult {
    let mut host = Playground::new();
    assert_eq!(listed(&host)?, Vec::<Value>::new());
    let first = output(host.run(SCENE, SCHEMA))?;
    assert_eq!(
        listed(&host)?,
        [
            toggle("kettle_full"),
            level("yuri_alignment_at_least", "yuri_alignment"),
        ]
    );
    let (_, unset) = until_stop(&mut host, first)?;
    assert_eq!(
        choices(&unset),
        [("bed", true), ("kettle", false), ("kiss", false)]
    );
    assert!(host.select("kettle").is_err());

    host.set_conditions(r#"{"kettle_full": true}"#)?;
    let first = output(host.run(SCENE, SCHEMA))?;
    let (_, set) = until_stop(&mut host, first)?;
    assert_eq!(
        choices(&set),
        [("bed", true), ("kettle", true), ("kiss", false)]
    );
    assert!(host.set_conditions("not json").is_err());
    Ok(())
}

#[test]
fn the_reader_fills_the_scenes_text_values() -> TestResult {
    let mut host = Playground::new();
    assert_eq!(host.values(), Vec::<String>::new());
    host.fill(r#"{"name": "Sora"}"#)?;
    let first = output(host.run(SALT, SALT_SCHEMA))?;
    assert_eq!(host.values(), ["name"]);
    assert_eq!(first["line"]["text"], "They drank salt water, Sora.");

    // A new name takes effect from the next line the runtime renders.
    host.fill(r#"{"name": "Kairi"}"#)?;
    assert_eq!(
        output(host.run(SALT, SALT_SCHEMA))?["line"]["text"],
        "They drank salt water, Kairi."
    );
    host.fill("{}")?;
    assert_eq!(
        output(host.run(SALT, SALT_SCHEMA))?["line"]["text"],
        "They drank salt water, ."
    );
    assert!(host.fill("not json").is_err());

    // Only text values get a field; a count the reader can't give stays missing.
    let counted = ":: start default\n> bind=(count:int=$count) @ffee6p8\n  {count} left.\n-> END\n";
    assert!(host.run(counted, EMPTY_SCHEMA).is_err());
    assert_eq!(host.values(), Vec::<String>::new());
    Ok(())
}

/// Every example the site offers compiles and plays to its end, with its own values filled in.
#[test]
fn every_example_plays_to_the_end() -> TestResult {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/playground");
    let mut played = 0;
    for folder in fs::read_dir(examples)? {
        let folder = folder?.path();
        let mut scenes = fs::read_dir(&folder)?
            .map(|entry| entry.map(|entry| entry.path()))
            .filter(|path| {
                path.as_ref().is_ok_and(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "recite")
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(scenes.len(), 1, "{} has one scene", folder.display());
        let scene = fs::read_to_string(scenes.remove(0))?;
        let schema = fs::read_to_string(folder.join("schema.toml"))?;
        let example: Value =
            serde_json::from_str(&fs::read_to_string(folder.join("example.json"))?)?;

        let mut host = Playground::new();
        host.fill(
            &example
                .get("values")
                .cloned()
                .unwrap_or_else(|| json!({}))
                .to_string(),
        )?;
        let mut event = output(host.run(&scene, &schema))?;
        // Every condition is yes, and every level is full, so locked choices open too.
        let yes: Map<String, Value> = listed(&host)?
            .into_iter()
            .map(|control| {
                let value = match control["control"].as_str() {
                    Some("level") => json!(100),
                    _ => json!(true),
                };
                (
                    control["name"].as_str().unwrap_or_default().to_owned(),
                    value,
                )
            })
            .collect();
        host.set_conditions(&Value::Object(yes).to_string())?;
        for _ in 0..100 {
            event = match event["kind"].as_str() {
                Some("line") => {
                    let text = event["line"]["text"].as_str().unwrap_or_default();
                    assert!(
                        !text.contains('{'),
                        "{} left a value unfilled: {text}",
                        folder.display()
                    );
                    output(host.advance())?
                }
                Some("effect") if event["effect"]["mode"] == "blocking" => {
                    output(host.acknowledge())?
                }
                Some("effect") => output(host.advance())?,
                Some("prompt") => {
                    let (id, _) = *choices(&event)
                        .iter()
                        .find(|(_, available)| *available)
                        .expect("an available choice");
                    output(host.select(id))?
                }
                _ => break,
            };
        }
        assert_eq!(event["kind"], "end", "{} ends", folder.display());
        played += 1;
    }
    assert!(played > 0);
    Ok(())
}

#[test]
fn only_yes_or_no_conditions_without_arguments_can_be_set() -> TestResult {
    let schema = r#"schema_version = 1

[producer]
id = "test"

[conditions.has_power]

[conditions.mood]
returns = "enum:mood"

[types.mood]
kind = "enum"
values = ["calm", "cross"]
"#;
    let mut host = Playground::new();
    let scene = ":: start default\n:if has_power()\n  -> END\n:else\n  -> END\n";
    assert_eq!(output(host.run(scene, schema))?["kind"], "end");
    assert_eq!(listed(&host)?, [toggle("has_power")]);
    let asks_mood =
        ":: start default\n:match mood()\n  :case calm\n    -> END\n  :case _\n    -> END\n";
    let failed = host.run(asks_mood, schema);
    assert!(
        failed
            .as_ref()
            .is_err_and(|error| error.contains("yes-or-no conditions with no arguments")),
        "{failed:?}"
    );
    Ok(())
}

#[test]
fn edits_use_the_compiler_and_invalid_runs_clear_the_previous_session() -> TestResult {
    let mut host = Playground::new();
    assert!(
        output(host.run(
            &SCENE.replace("Look who's still up.", "Changed in the browser."),
            SCHEMA
        ))?["line"]["text"]
            .as_str()
            .expect("line")
            .contains("Changed in the browser.")
    );
    let failed = output(host.run(":: start default\n-> missing\n", EMPTY_SCHEMA))?;
    assert_eq!(failed["kind"], "diagnostics");
    assert!(
        failed["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["span"]["start"]["line"] == 2)
    );
    assert!(host.advance().is_err());
    assert!(host.run(&"x".repeat(65_537), SCHEMA).is_err());
    assert!(host.run(SCENE, &"#".repeat(65_537)).is_err());
    Ok(())
}

#[test]
fn the_scene_is_checked_against_the_schema() -> TestResult {
    let mut host = Playground::new();
    let renamed = output(host.run(
        SCENE,
        &SCHEMA.replace("[effects.play_sfx]", "[effects.play_sound]"),
    ))?;
    assert_eq!(renamed["kind"], "diagnostics");
    assert!(
        renamed["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "RECITE_VALIDATE017")
    );
    let malformed = output(host.run(SCENE, "schema_version = \n"))?;
    assert_eq!(malformed["kind"], "diagnostics");
    assert!(host.advance().is_err());
    Ok(())
}

#[test]
fn invalid_choices_and_silent_cycles_fail_without_fake_host_semantics() -> TestResult {
    let mut host = Playground::new();
    output(host.run(SCENE, SCHEMA))?;
    assert!(host.select("bed").is_err());
    assert!(
        host.run(":: loop default\n-> loop\n", EMPTY_SCHEMA)
            .is_err()
    );
    let event = output(host.run(SCENE, SCHEMA))?;
    assert_eq!(event["line"]["id"], "still_up");
    Ok(())
}

#[test]
fn diagnostic_records_preserve_crlf_locations_and_unicode_source() -> TestResult {
    let mut host = Playground::new();
    let failed = output(host.run(
        ":: start default\r\n> @ffee6p8\r\n  😀\r\n-> missing\r\n",
        EMPTY_SCHEMA,
    ))?;
    let diagnostics = failed["diagnostics"].as_array().expect("diagnostics");
    assert!(
        diagnostics.iter().any(
            |diagnostic| diagnostic["version"] == 1 && diagnostic["span"]["start"]["line"] == 4
        )
    );
    assert_eq!(
        output(host.run(":: start default\n> @ffee6p8\n  😀\n-> END\n", EMPTY_SCHEMA))?["line"]["text"],
        "😀"
    );
    Ok(())
}

#[test]
fn blocking_effects_need_explicit_simulated_completion() -> TestResult {
    let schema = "schema_version = 1\n\n[producer]\nid = \"test\"\n\n[effects.restore_power]\nmodes = [\"blocking\"]\nparams = [{ name = \"watts\", type = \"int\" }]\n";
    let mut host = Playground::new();
    let event = output(host.run(":: start default\n! blocking restore_power(9223372036854775807)\n> @ffee6p8\n  Power requested.\n-> END\n", schema))?;
    assert_eq!(event["kind"], "effect");
    assert_eq!(event["effect"]["function"], "restore_power");
    assert_eq!(event["effect"]["mode"], "blocking");
    assert_eq!(event["effect"]["args"][0]["type"], "integer");
    assert_eq!(event["effect"]["args"][0]["value"], "9223372036854775807");
    assert!(host.advance().is_err());
    assert_eq!(
        output(host.acknowledge())?["line"]["text"],
        "Power requested."
    );
    Ok(())
}

#[test]
fn an_at_least_condition_compares_its_number_with_the_readers_level() -> TestResult {
    let schema = r#"schema_version = 1

[producer]
id = "test"

[conditions.trust_at_least]
params = [{ name = "level", type = "int" }]

[conditions.trust_above]
params = [{ name = "level", type = "int" }]
"#;
    let scene = concat!(
        ":: start default\n",
        "> @ask\n",
        "  Well?\n",
        "  ? requires=(trust_at_least(3)) @trusted\n",
        "    Trust me.\n",
        "    -> END\n",
        "  ? @leave\n",
        "    Leave.\n",
        "    -> END\n",
    );
    let mut host = Playground::new();
    let prompt = output(host.run(scene, schema))?;
    assert_eq!(
        listed(&host)?,
        [level("trust_at_least", "trust")],
        "only an `…_at_least` name says how its number compares"
    );
    assert_eq!(choices(&prompt), [("trusted", false), ("leave", true)]);

    for (level, available) in [(2, false), (3, true), (100, true)] {
        host.set_conditions(&json!({ "trust_at_least": level }).to_string())?;
        let rechecked = output(host.recheck())?;
        assert_eq!(
            choices(&rechecked),
            [("trusted", available), ("leave", true)],
            "level {level}"
        );
    }
    Ok(())
}

#[test]
fn full_yuri_alignment_unlocks_the_kiss() -> TestResult {
    let mut host = Playground::new();
    let first = output(host.run(SCENE, SCHEMA))?;
    let (_, prompt) = until_stop(&mut host, first)?;
    let kiss = &prompt["choices"][2];
    assert_eq!(kiss["text"], "【YURI ALIGNMENT】 You two should just kiss.");
    assert_eq!(kiss["available"], false);

    host.set_conditions(r#"{"yuri_alignment_at_least": 99}"#)?;
    assert_eq!(choices(&output(host.recheck())?)[2], ("kiss", false));
    host.set_conditions(r#"{"yuri_alignment_at_least": 100}"#)?;
    assert_eq!(choices(&output(host.recheck())?)[2], ("kiss", true));

    let chosen = output(host.select("kiss"))?;
    let (lines, smooch) = until_stop(&mut host, chosen)?;
    assert_eq!(lines, ["kiss_what", "kiss_hovering"]);
    assert_eq!(smooch["effect"]["function"], "play_sfx");
    Ok(())
}
