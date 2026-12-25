#![cfg(test)]
//! The code `recite import --game` writes. The engine checks play it.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

const MARKET: &str = include_str!("../../../fixtures/import/market.yarn");

/// Imports `script` for `game` into `out`.
fn import(root: &Path, script: &str, game: &str) -> std::process::Output {
    let script = write_file(root, "market.yarn", script);
    run(recite()
        .arg("import")
        .arg(script)
        .args(["--game", game, "--output"])
        .arg(root.join("out")))
}

#[test]
fn each_game_gets_types_and_code_that_the_project_validates_with() {
    for (game, calls, state, answer) in [
        (
            "unity",
            "DialogueCalls.cs",
            "DialogueState.cs",
            "(DialogueCalls.GoldAtLeastCondition condition) => Gold >= condition.Value",
        ),
        (
            "godot",
            "dialogue_calls.gd",
            "dialogue_state.gd",
            "return gold >= condition.value",
        ),
        (
            "typescript",
            "dialogue-calls.ts",
            "dialogue-state.ts",
            "goldAtLeast: ({ value }) => this.gold >= value,",
        ),
    ] {
        let temp = TempDir::new().expect("tempdir");
        let output = import(temp.path(), MARKET, game);
        output.assert_success();
        output.assert_stderr_contains("3 parts of it are marked TODO for you to write");
        let project = temp.path().join("out");
        assert!(project.join("game").join(calls).is_file());
        let text = fs::read_to_string(project.join("game").join(state)).expect("state");
        assert!(text.contains(answer), "{text}");
        assert_eq!(text.matches("TODO: ").count(), 3, "{text}");
        run(recite()
            .args(["project", "validate", "--fresh"])
            .arg(&project))
        .assert_success();
    }
}

#[test]
fn a_starting_value_is_a_warning_only_without_code_to_put_it_in() {
    let temp = TempDir::new().expect("tempdir");
    let script = write_file(temp.path(), "market.yarn", MARKET);
    let preview = run(recite().arg("import").arg(&script));
    preview.assert_success();
    preview.assert_stderr_contains("--accept-partial");
    let preview = run(recite()
        .arg("import")
        .arg(&script)
        .args(["--game", "godot"]));
    preview.assert_success();
    preview.assert_stderr_contains("--game godot --output");
    assert!(
        !stderr(&preview).contains("warning"),
        "{}",
        stderr(&preview)
    );
}

#[test]
fn a_variable_with_a_name_the_class_uses_gets_another() {
    let temp = TempDir::new().expect("tempdir");
    let script = "title: Start\n---\n{$attach} {$goldCoins}\n===\n";
    import(temp.path(), script, "typescript").assert_success();
    let state = temp.path().join("out/game/dialogue-state.ts");
    let state = fs::read_to_string(state).expect("state");
    assert!(state.contains("attach: this.attach_2,"), "{state}");
    assert!(state.contains("gold_coins: this.goldCoins,"), "{state}");
}

#[test]
fn a_name_that_code_cannot_have_gets_another() {
    let temp = TempDir::new().expect("tempdir");
    let script = concat!(
        "title: Start\n---\n???: Who's there?\n\u{1f438}: Me.\nNadia: Hi.\nNADIA: HI!\n",
        "<<give_item 1>>\n<<giveItem 1>>\n<<audio 1>>\n<<constructor 2>>\n",
        "<<if time() == \"Low\">>\nHi.\n<<elseif time() == \"low\">>\nHi.\n",
        "<<endif>>\n===\n",
    );
    for (game, calls, names) in [
        (
            "unity",
            "DialogueCalls.cs",
            [
                "namespace DialogueCalls",
                "string Speaker = ",
                "string Speaker2 = ",
                "struct GiveItem2Effect ",
            ],
        ),
        (
            "godot",
            "dialogue_calls.gd",
            [
                "const SPEAKER := ",
                "const SPEAKER_2 := ",
                "\tLOW_2 = ",
                "class Audio2Effect:",
            ],
        ),
        (
            "typescript",
            "dialogue-calls.ts",
            [
                "  speaker: ",
                "  speaker2: ",
                "  constructor2: ",
                "  giveItem2: ",
            ],
        ),
    ] {
        let root = temp.path().join(game);
        fs::create_dir(&root).expect("folder");
        import(&root, script, game).assert_success();
        let project = root.join("out");
        let types = fs::read_to_string(project.join("game").join(calls)).expect("types");
        for name in names {
            assert!(types.contains(name), "{name} is missing from {types}");
        }
        run(recite()
            .args(["project", "validate", "--fresh"])
            .arg(&project))
        .assert_success();
    }
}

#[test]
fn a_declaration_that_was_not_understood_is_reported_with_or_without_code() {
    let temp = TempDir::new().expect("tempdir");
    let script = "title: Start\n---\n<<declare $hp = 10 * 2>>\n{$hp}\n===\n";
    let output = import(temp.path(), script, "unity");
    assert!(!output.status.success());
    output.assert_stderr_contains("`<<declare $hp = 10 * 2>>` is left out.");
}

#[test]
fn no_code_is_written_when_there_is_nothing_to_write() {
    let temp = TempDir::new().expect("tempdir");
    let output = import(temp.path(), "title: Start\n---\nNadia: Hi.\n===\n", "unity");
    output.assert_success();
    output.assert_stderr_contains("this dialogue has no conditions, effects or variables");
    assert!(!temp.path().join("out/game").exists());

    let temp = TempDir::new().expect("tempdir");
    let script = write_file(temp.path(), "a.twee", ":: Start\nHello.\n");
    let output = run(recite()
        .arg("import")
        .arg(script)
        .args(["--game", "unity", "--output"])
        .arg(temp.path().join("out")));
    output.assert_success();
    output.assert_stderr_contains("the project has no schema");
    assert!(!temp.path().join("out/game").exists());
}
