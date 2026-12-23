#![cfg(test)]
//! `recite project upgrade` carries the game's Rust code across renames in Recite's API.

use std::fs;

use recite_runtime::ConditionValue;
use recite_runtime::preview::{PreviewConditionRequestId, PreviewConditionResult};
use tempfile::TempDir;

use crate::support;
use support::*;

/// Compiled here, so what the upgrade writes is checked against the API it moves to.
#[path = "upgrade_host_rust/after.rs"]
mod after;

const BEFORE: &str = include_str!("upgrade_host_rust/before.rs");
const AFTER: &str = include_str!("upgrade_host_rust/after.rs");

const PACKAGE: &str = "[package]\nname = \"inn\"\nversion = \"0.1.0\"\n";
const SCENE: &str = ":: start default\n> @greet\n  Welcome back.\n-> END\n";

/// A game whose Recite project is in `dialogue/`.
fn game(files: &[(&str, &str)]) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(&temp.path().join("dialogue"), "");
    write_recite(temp.path(), "dialogue/src/inn.recite", SCENE);
    for (name, text) in files {
        write_file(temp.path(), name, text);
    }
    temp
}

fn read(temp: &TempDir, relative: &str) -> String {
    fs::read_to_string(temp.path().join(relative)).expect("read game file")
}

/// Upgrades the one file and returns it.
fn upgraded(text: &str) -> String {
    let temp = game(&[("Cargo.toml", PACKAGE), ("src/main.rs", text)]);
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "dialogue"])
        .assert_success();
    read(&temp, "src/main.rs")
}

#[test]
fn preview_answers_become_results_and_the_code_compiles() {
    assert_eq!(upgraded(BEFORE), AFTER);

    let request = PreviewConditionRequestId::default();
    let willing = after::Oracle(true);
    assert!(after::is_refusal(&after::refusal(request)));
    assert!(!after::is_refusal(&after::command(request, &willing)));
    let yes = PreviewConditionResult::Value(ConditionValue::Bool(true));
    let refused = PreviewConditionResult::Value(ConditionValue::Bool(false));
    assert!(matches!(
        after::said(&after::command(request, &willing)),
        after::Asked::ConditionAnswer(result) if result == yes
    ));
    let asked = [refused, yes];
    assert_eq!(after::first_and_last(&asked), asked);
    let _ = after::reply;
}

#[test]
fn every_crate_in_the_workspace_is_upgraded_and_a_second_run_changes_nothing() {
    let old = "fn yes() -> recite_runtime::preview::ConditionAnswer { todo!() }\n";
    let new = old.replace("ConditionAnswer", "PreviewConditionResult");
    let temp = game(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"game\", \"tool\"]\n",
        ),
        ("game/Cargo.toml", PACKAGE),
        ("game/src/build/mod.rs", old),
        ("tool/src/main.rs", old),
        ("out/CACHEDIR.TAG", ""),
        ("out/generated.rs", old),
        ("vendored/recite/.cargo-checksum.json", "{}"),
        ("vendored/recite/lib.rs", old),
    ]);
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "--dry-run", "dialogue"])
        .assert_success()
        .assert_stderr(&format!(
            "would change ../game/src/build/mod.rs\n     1 - {old}     1 + {new}\
             would change ../tool/src/main.rs\n     1 - {old}     1 + {new}"
        ));
    assert_eq!(read(&temp, "tool/src/main.rs"), old);

    let upgrade = || {
        recite()
            .current_dir(temp.path())
            .args(["project", "upgrade", "dialogue"])
            .assert_success()
    };
    upgrade().assert_stderr("changed ../game/src/build/mod.rs\nchanged ../tool/src/main.rs\n");
    for changed in ["game/src/build/mod.rs", "tool/src/main.rs"] {
        assert_eq!(read(&temp, changed), new);
    }
    for kept in ["out/generated.rs", "vendored/recite/lib.rs"] {
        assert_eq!(read(&temp, kept), old);
    }
    upgrade().assert_stderr("nothing to upgrade; the project is current\n");
}

#[test]
fn a_type_the_game_declares_under_an_old_name_is_left_alone() {
    let own = "pub enum ConditionAnswer { Yes }\n";
    let uses_own = "use crate::own::ConditionAnswer;\nfn yes() { ConditionAnswer::Yes; }\n";
    let uses_recites =
        "use recite_runtime::preview::{self, ConditionAnswer};\nfn no(_: ConditionAnswer) {}\n";
    let temp = game(&[
        ("Cargo.toml", PACKAGE),
        ("src/own.rs", own),
        ("src/uses_own.rs", uses_own),
        ("src/uses_recites.rs", uses_recites),
    ]);
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "dialogue"])
        .assert_success()
        .assert_stderr("changed ../src/uses_recites.rs\n");
    assert_eq!(read(&temp, "src/own.rs"), own);
    assert_eq!(read(&temp, "src/uses_own.rs"), uses_own);
    assert_eq!(
        read(&temp, "src/uses_recites.rs"),
        uses_recites.replace("ConditionAnswer", "PreviewConditionResult")
    );
}

#[test]
fn an_answer_method_is_renamed_only_beside_the_preview_api() {
    let call = "fn ask(quiz: &mut Quiz) { quiz.answer(1, 2, 3); }\n";
    assert_eq!(upgraded(call), call);
    let shorter = "use recite_runtime::preview;\nfn ask(quiz: &mut Quiz) { quiz.answer(1); }\n";
    assert_eq!(upgraded(shorter), shorter);
}

#[test]
fn an_import_the_new_name_already_covers_is_removed() {
    let both = concat!(
        "\u{feff}use recite_runtime::preview::PreviewConditionResult;\r\n",
        "#[allow(deprecated)]\r\n",
        "pub(crate) use recite_runtime::preview::{ConditionAnswer};\r\n",
        "mod tests {\r\n",
        "    use recite_runtime::preview::ConditionAnswer;\r\n",
        "    use recite_runtime::preview::ConditionAnswer as Reply;\r\n",
        "}\r\n",
    );
    assert_eq!(
        upgraded(both),
        concat!(
            "\u{feff}use recite_runtime::preview::PreviewConditionResult;\r\n",
            "mod tests {\r\n",
            "    use recite_runtime::preview::PreviewConditionResult;\r\n",
            "    use recite_runtime::preview::PreviewConditionResult as Reply;\r\n",
            "}\r\n",
        )
    );
}

#[test]
fn a_copied_answer_becomes_a_clone_of_the_whole_value() {
    let copy = |value: &str| {
        upgraded(&format!(
            "use recite_runtime::preview::PreviewConditionResult;\nfn copy() {{ {value}; }}\n"
        ))
    };
    for (old, new) in [
        (
            "PreviewConditionResult::from_answer(&asked.last()?.answer)",
            "asked.last()?.answer.clone()",
        ),
        (
            "PreviewConditionResult::from_answer(&*shared)",
            "(*shared).clone()",
        ),
        (
            "PreviewConditionResult::from(&PreviewConditionResult::from_answer(&x))",
            "x.clone().clone()",
        ),
        (
            "PreviewConditionResult::from(owned)",
            "PreviewConditionResult::from(owned)",
        ),
    ] {
        assert!(
            copy(old).contains(&format!("{{ {new}; }}")),
            "{old}: {}",
            copy(old)
        );
    }
}

#[test]
fn names_reached_by_a_glob_or_a_full_path_are_renamed() {
    let glob = concat!(
        "use recite_runtime::preview::*;\n",
        "fn ask(result: ConditionAnswer) { PreviewSession::answer(session, id, result, inputs); }\n",
    );
    let path = "fn ask() { recite_runtime::preview::PreviewSession::answer(s, id, r, inputs); }\n";
    let own = "use crate::own::PreviewSession;\nfn ask() { PreviewSession::answer(1, 2, 3, 4); }\n";
    let temp = game(&[
        ("Cargo.toml", PACKAGE),
        (
            "src/own.rs",
            "pub struct ConditionAnswer;\npub struct PreviewSession;\n",
        ),
        ("src/glob.rs", glob),
        ("src/path.rs", path),
        ("src/uses_own.rs", own),
    ]);
    recite()
        .current_dir(temp.path())
        .args(["project", "upgrade", "dialogue"])
        .assert_success()
        .assert_stderr("changed ../src/glob.rs\nchanged ../src/path.rs\n");
    assert_eq!(
        read(&temp, "src/glob.rs"),
        glob.replace("ConditionAnswer", "PreviewConditionResult")
            .replace("::answer", "::resolve")
    );
    assert_eq!(
        read(&temp, "src/path.rs"),
        path.replace("::answer", "::resolve")
    );
    assert_eq!(read(&temp, "src/uses_own.rs"), own);
}
