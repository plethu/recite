#![cfg(test)]
//! `recite export --game`. The engine checks compile and play what it writes.

use std::path::Path;
use std::process::Output;

use tempfile::TempDir;

use crate::support;
use support::*;

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[project]\n",
    "schema = \"schema.json\"\n\n",
    "[[scenes]]\n",
    "id = \"mill\"\n",
    "asset = \"build/mill.recitec\"\n",
    "block = \"road\"\n",
);

/// An effect and a condition that share a name, and one of each that the dialogue doesn't use.
const SCHEMA: &str = r#"{
  "schema_version": 1,
  "types": { "side": { "kind": "enum", "values": ["left", "right"] } },
  "inputs": { "equals": { "type": "string" }, "unused": { "type": "int" } },
  "conditions": {
    "gate": { "params": [{ "name": "on", "type": "enum:side" }] },
    "spare": { "params": [] }
  },
  "effects": {
    "gate": { "modes": ["immediate", "blocking"], "params": [{ "name": "to", "type": "enum:side" }] },
    "spare": { "modes": ["immediate"], "params": [] }
  }
}"#;

const DIALOGUE: &str = concat!(
    ":: road default\n",
    "> @shut\n  The mill road's shut, {equals}.\n",
    ":if gate(left)\n",
    "  ! immediate gate(right)\n",
    "-> END\n",
);

fn workspace(manifest: &str, dialogue: &str) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    write_file(&root, "recite.project.toml", manifest);
    write_file(&root, "schema.json", SCHEMA);
    write_file(&root, "src/road.recite", dialogue);
    temp
}

fn export(from: &Path, args: &[&str]) -> Output {
    let mut command = recite();
    command
        .current_dir(from)
        .args(["export", "mill", "--format"])
        .args(args);
    run(&mut command)
}

fn read(temp: &TempDir, path: &str) -> String {
    std::fs::read_to_string(temp.path().join("out").join(path)).expect("exported file")
}

fn names(temp: &TempDir, folder: &str) -> Vec<String> {
    let mut names = std::fs::read_dir(temp.path().join("out").join(folder))
        .expect("folder")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("name")
        })
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn unity_gets_a_handler_for_each_call_the_dialogue_uses() {
    let temp = workspace(MANIFEST, DIALOGUE);
    let output = export(
        temp.path(),
        &[
            "ink",
            "--game",
            "unity",
            "--accept-partial",
            "--output",
            "out",
        ],
    );
    output.assert_success();
    assert!(
        stderr(&output).contains("2 handlers to finish in "),
        "{}",
        stderr(&output)
    );
    // The effect took the short name first.
    assert_eq!(
        names(&temp, "game/Handlers"),
        ["GateConditionHandler.cs", "GateHandler.cs"]
    );
    assert_eq!(
        read(&temp, "game/Handlers/GateHandler.cs"),
        concat!(
            "using System;\n\nnamespace DialogueHandlers\n{\n",
            "    public sealed class GateHandler : IEffectHandler<GateEffect>\n    {\n",
            "        // TODO: take what this needs in the constructor, such as your inventory.\n",
            "        public void Handle(GateEffect effect)\n        {\n",
            "            throw new NotImplementedException();\n        }\n    }\n}\n",
        )
    );
    let bindings = read(&temp, "game/DialogueBindings.cs");
    // Every C# type has an `Equals`, so the placeholder's field can't have that name.
    for expected in [
        "public string Equals_2 = \"\";",
        "story.variablesState[\"equals\"] = Equals_2;",
        "To = DialogueNames.ReadSide(",
        // An Ink function can't share its name either.
        "story.BindExternalFunctionGeneral(\"gate_2\", arguments => { gateEffect.Handle(",
    ] {
        assert!(bindings.contains(expected), "{expected}\n{bindings}");
    }
    assert!(!bindings.contains("Spare"), "{bindings}");
}

#[test]
fn yarn_spinner_waits_for_an_effect_that_can_block() {
    let temp = workspace(MANIFEST, DIALOGUE);
    export(
        temp.path(),
        &[
            "yarn",
            "--game",
            "unity",
            "--accept-partial",
            "--output",
            "out",
        ],
    )
    .assert_success();
    let handler = read(&temp, "game/Handlers/GateHandler.cs");
    assert!(handler.contains("using Yarn.Unity;\n"), "{handler}");
    assert!(
        handler.contains("public YarnTask Handle(GateEffect effect)"),
        "{handler}"
    );
}

#[test]
fn typescript_gets_a_module_for_each_handler() {
    let temp = workspace(MANIFEST, DIALOGUE);
    export(
        temp.path(),
        &[
            "ink",
            "--game",
            "typescript",
            "--accept-partial",
            "--output",
            "out",
        ],
    )
    .assert_success();
    assert_eq!(
        names(&temp, "game/handlers"),
        ["gate-condition-handler.ts", "gate-handler.ts"]
    );
    let bindings = read(&temp, "game/dialogue-bindings.ts");
    assert!(
        bindings.contains("  gate(call: GateEffect): void;\n"),
        "{bindings}"
    );
    assert!(
        bindings.contains("  gate(call: GateCondition): boolean;\n"),
        "{bindings}"
    );
}

#[test]
fn a_preview_repeats_the_game_in_the_command() {
    let temp = workspace(MANIFEST, DIALOGUE);
    let output = export(temp.path(), &["ink", "--game", "unity"]);
    output.assert_success();
    let shown = stderr(&output);
    assert!(
        shown.ends_with(
            "  recite export mill --format ink --game unity --accept-partial --output mill-ink\n"
        ),
        "{shown}"
    );
}

#[test]
fn an_export_without_game_code_says_why() {
    let line = ":: road default\n> @shut\n  The mill road's shut.\n-> END\n";
    let no_schema = MANIFEST.replace("[project]\nschema = \"schema.json\"\n\n", "");
    for (manifest, reason) in [
        (
            MANIFEST,
            "this dialogue has no conditions, effects or variables",
        ),
        (no_schema.as_str(), "the project has no schema"),
    ] {
        let temp = workspace(manifest, line);
        let output = export(
            temp.path(),
            &[
                "ink",
                "--game",
                "unity",
                "--accept-partial",
                "--output",
                "out",
            ],
        );
        output.assert_success();
        let shown = stderr(&output);
        assert!(
            shown.contains(&format!("wrote no game code: {reason}")),
            "{shown}"
        );
        assert!(!temp.path().join("out/game").exists());
    }
}

#[test]
fn a_game_the_format_has_no_code_for_is_refused() {
    let temp = workspace(MANIFEST, DIALOGUE);
    for (format, game, expected) in [
        (
            "yarn",
            "typescript",
            "--game typescript only works with --format ink\n",
        ),
        (
            "twee",
            "unity",
            "--game only works with --format ink or yarn\n",
        ),
        (
            "script",
            "unity",
            "--game only works with --format ink or yarn\n",
        ),
    ] {
        let output = export(temp.path(), &[format, "--game", game, "--output", "out"]);
        output.assert_failure();
        assert!(stderr(&output).contains(expected), "{}", stderr(&output));
        assert!(!temp.path().join("out").exists());
    }
}
