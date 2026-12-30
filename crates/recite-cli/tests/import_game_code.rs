#![cfg(test)]
//! The code `recite import --game` writes. The engine checks play it.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

const MARKET: &str = include_str!("../../../fixtures/import/market.yarn");
const MARKET_INK: &str = include_str!("../../../fixtures/import/market.ink");

/// Imports `script` for `game` into `out`.
fn import(root: &Path, script: &str, game: &str) -> std::process::Output {
    import_file(root, "market.yarn", script, game, &[])
}

fn import_file(
    root: &Path,
    name: &str,
    script: &str,
    game: &str,
    options: &[&str],
) -> std::process::Output {
    let script = write_file(root, name, script);
    run(recite()
        .arg("import")
        .arg(script)
        .args(options)
        .args(["--game", game, "--output"])
        .arg(root.join("out")))
}

#[test]
fn each_game_gets_types_and_code_that_the_project_validates_with() {
    for (game, calls, state, answer, handlers) in [
        (
            "unity",
            "DialogueCalls.cs",
            "DialogueState.cs",
            "(DialogueCalls.GoldAtLeastCondition condition) => Gold >= condition.Value",
            [
                "Handlers/GiveItemHandler.cs",
                "Handlers/HasItemHandler.cs",
                "Handlers/TideHandler.cs",
            ],
        ),
        (
            "godot",
            "dialogue_calls.gd",
            "dialogue_state.gd",
            "return gold >= condition.value",
            [
                "handlers/give_item_handler.gd",
                "handlers/has_item_handler.gd",
                "handlers/tide_handler.gd",
            ],
        ),
        (
            "typescript",
            "dialogue-calls.ts",
            "dialogue-state.ts",
            "goldAtLeast: ({ value }) => this.gold >= value,",
            [
                "handlers/give-item-handler.ts",
                "handlers/has-item-handler.ts",
                "handlers/tide-handler.ts",
            ],
        ),
    ] {
        let temp = TempDir::new().expect("tempdir");
        let output = import(temp.path(), MARKET, game);
        output.assert_success();
        output.assert_stderr_contains("3 handlers to finish in ");
        let project = temp.path().join("out");
        assert!(project.join("game").join(calls).is_file());
        let text = fs::read_to_string(project.join("game").join(state)).expect("state");
        assert!(text.contains(answer), "{text}");
        assert!(!text.contains("TODO"), "{text}");
        for handler in handlers {
            let path = project.join("game").join(handler);
            let text = fs::read_to_string(&path).expect("handler");
            assert_eq!(text.matches("TODO: ").count(), 1, "{text}");
        }
        run(recite()
            .args(["project", "validate", "--fresh"])
            .arg(&project))
        .assert_success();

        // The same dialogue in Ink needs the same code.
        let temp = TempDir::new().expect("tempdir");
        let converted = import_file(
            temp.path(),
            "market.ink",
            MARKET_INK,
            game,
            &["--accept-partial"],
        );
        converted.assert_success();
        converted.assert_stderr_contains("locked option");
        let ink = temp.path().join("out/game").join(state);
        assert_eq!(fs::read_to_string(ink).expect("state"), text);
    }
}

#[test]
fn a_script_without_variables_gets_only_handlers() {
    for (game, state, handlers) in [
        (
            "unity",
            "DialogueState.cs",
            [
                "Handlers/IDialogueEffectHandler.cs",
                "Handlers/IDialogueHandler.cs",
            ],
        ),
        (
            "godot",
            "dialogue_state.gd",
            ["handlers/idialogue_handler.gd", "dialogue_calls.gd"],
        ),
        (
            "typescript",
            "dialogue-state.ts",
            ["handlers/idialogue-handler.ts", "dialogue-calls.ts"],
        ),
    ] {
        let temp = TempDir::new().expect("tempdir");
        // Unity's handlers implement an interface with the name this would get.
        let script = "title: Start\n---\n<<i_dialogue>>\n===\n";
        let output = import(temp.path(), script, game);
        output.assert_success();
        output.assert_stderr_contains("1 handler to finish in ");
        let folder = temp.path().join("out/game");
        assert!(!folder.join(state).exists());
        for handler in handlers {
            assert!(folder.join(handler).is_file(), "{handler}");
        }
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
    output.assert_stderr_contains("can't convert `<<declare $hp = 10 * 2>>`.");
}

#[test]
fn no_code_is_written_when_there_is_nothing_to_write() {
    let temp = TempDir::new().expect("tempdir");
    let output = import(temp.path(), "title: Start\n---\nNadia: Hi.\n===\n", "unity");
    output.assert_success();
    output.assert_stderr_contains("this dialogue has no conditions, effects or variables");
    assert!(!temp.path().join("out/game").exists());

    let temp = TempDir::new().expect("tempdir");
    write_file(temp.path(), "a.json", r#"[{"node":"a","text":"Hello."}]"#);
    write_file(temp.path(), "m.json", r#"{"block":"node","text":"text"}"#);
    let output = run(recite()
        .current_dir(temp.path())
        .args(["import", "a.json", "--mapping", "m.json"])
        .args(["--game", "unity", "--output"])
        .arg(temp.path().join("out")));
    output.assert_success();
    output.assert_stderr_contains("the project has no schema");
    assert!(!temp.path().join("out/game").exists());
}
