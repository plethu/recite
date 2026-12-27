#![cfg(test)]
//! What becomes of Yarn's variables, which Recite leaves to the game.
use std::cell::Cell;

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::ast::EffectMode;
use recite_core::compiled::SchemaFingerprint;
use recite_import::{ImportFile, ImportReport, ImportRequest, SourceFamily, import};
use recite_runtime::{
    ConditionArgument, ConditionEvaluationError, ConditionQuery, ConditionValue, DialogueArgument,
    DialogueEffectRequest, DialogueEvent, EffectAck, acknowledge_effect, next, start_scene,
};

#[test]
fn a_comparison_becomes_a_condition() {
    for (yarn, recite) in [
        ("$met", "met()"),
        ("not $met", "not met()"),
        ("$met == false", "not met()"),
        ("$metNadia", "met_nadia()"),
        ("$gold > 3", "gold_over(3)"),
        ("$gold gte 3", "gold_at_least(3)"),
        ("$gold < -3", "gold_under(-3)"),
        ("$gold <= 3", "gold_at_most(3)"),
        ("$gold is 3", "gold_is(3)"),
        ("$gold != 3", "not gold_is(3)"),
        ("3 > $gold", "gold_under(3)"),
        ("3 <= $gold", "gold_at_least(3)"),
        ("$price > 3", "price_over(3.0)"),
        ("$mood == \"calm\"", "mood_is(\"calm\")"),
        (
            "$met and ($gold > 3 or a())",
            "met() and (gold_over(3) or a())",
        ),
    ] {
        let report = node(&format!("<<if {yarn}>>\nHi.\n<<endif>>"));
        let source = &report.files[0].source;
        assert!(
            source.contains(&format!("\n:if {recite}\n")),
            "{yarn}\n{source}"
        );
    }
}

#[test]
fn a_set_becomes_an_effect_that_waits() {
    for (yarn, recite) in [
        ("$gold = 3", "set_gold(3)"),
        ("$gold to -3", "set_gold(-3)"),
        ("$gold += 3", "change_gold(3)"),
        ("$gold -= 3", "change_gold(-3)"),
        ("$gold = $gold + 3", "change_gold(3)"),
        ("$gold = 3 + $gold", "change_gold(3)"),
        ("$gold = $gold - 3", "change_gold(-3)"),
        ("$price += 3", "change_price(3.0)"),
        ("$met = true", "set_met(true)"),
        ("$mood = \"so >> so\"", "set_mood(\"so >> so\")"),
    ] {
        let report = node(&format!("<<set {yarn}>>"));
        let source = &report.files[0].source;
        assert!(
            source.contains(&format!("\n! blocking {recite}\n")),
            "{yarn}\n{source}"
        );
    }
}

#[test]
fn a_calculation_is_held_back() {
    for (yarn, reason) in [
        (
            "<<set $gold = $gold * 2>>",
            "Do `$gold = $gold * 2` in your game",
        ),
        ("<<set $gold = $silver>>", "Do `$gold = $silver`"),
        ("<<set $met = !$met>>", "Do `$met = !$met`"),
        ("<<set $gold = 3 - $gold>>", "Do `$gold = 3 - $gold`"),
        (
            "<<if $gold > $silver>>\nHi.\n<<endif>>",
            "only compare a variable with a value",
        ),
        (
            "<<if not $gold > 3>>\nHi.\n<<endif>>",
            "only compare a variable with a value",
        ),
        (
            "<<if $gold>>\nHi.\n<<endif>>",
            "`$gold` has more than one type",
        ),
        (
            "<<set $gold = \"three\">>",
            "`$gold` has more than one type",
        ),
        ("<<if has($gold)>>\nHi.\n<<endif>>", "look up `$gold`"),
    ] {
        let details = details(&node(yarn));
        assert!(
            details.iter().any(|detail| detail.contains(reason)),
            "{yarn}\n{details:#?}"
        );
    }
}

/// A name for a variable's condition can already be one of the script's own functions.
#[test]
fn a_variable_does_not_take_a_functions_name() {
    let report =
        node("<<if gold_over(1) and $gold > 1>>\n<<set_gold 1>>\n<<set $gold = 1>>\n<<endif>>");
    let source = &report.files[0].source;
    for expected in [
        ":if gold_over(1) and gold_over_2(1)\n",
        "! blocking set_gold(1)\n",
        "! blocking set_gold_2(1)\n",
    ] {
        assert!(source.contains(expected), "{source}");
    }
}

/// An answer that no case expects stops a Recite dialogue, and Yarn Spinner goes on.
#[test]
fn an_answer_with_no_case_is_passed_over() {
    let report = node("<<if tide() == \"low\">>\nLow.\n<<endif>>\nBye.");
    let answer = |_: ConditionQuery<'_>| Ok(ConditionValue::EnumVariant("high".into()));
    let lines = play(&report, &answer, &|_| {});
    assert_eq!(lines, ["Bye."]);
}

#[test]
fn a_condition_sees_what_a_set_before_it_changed() {
    let report = node(concat!(
        "<<set $gold += 5>>\n",
        "<<if $gold > 3>>\nRich.\n<<endif>>\n",
        "<<set $gold = 0>>\n",
        "<<if $gold > 3>>\nStill rich.\n<<endif>>\n",
        "Bye.",
    ));
    let gold = Cell::new(0);
    let answer = |query: ConditionQuery<'_>| match query.arguments().iter().next() {
        Some(ConditionArgument::Integer(least)) => Ok(ConditionValue::Bool(gold.get() > least)),
        argument => Err(ConditionEvaluationError::new(format!("{argument:?}"))),
    };
    let act = |effect: &DialogueEffectRequest| match (effect.function.as_str(), &effect.args[..]) {
        ("set_gold", [DialogueArgument::Integer(value)]) => gold.set(*value),
        ("change_gold", [DialogueArgument::Integer(value)]) => gold.set(gold.get() + value),
        call => panic!("{call:?}"),
    };
    assert_eq!(play(&report, &answer, &act), ["Rich.", "Bye."]);
}

/// Plays as the engine adapters do: a game gets every event up to the next pause at once.
fn play(
    report: &ImportReport,
    answer: &dyn Fn(ConditionQuery<'_>) -> Result<ConditionValue, ConditionEvaluationError>,
    act: &dyn Fn(&DialogueEffectRequest),
) -> Vec<String> {
    let options = CompileOptions::for_asset("a", SchemaFingerprint::NoSchema).expect("options");
    let source = &report.files[0].source;
    let compiled = compile_inputs([CompileInput::new("a.recite", source)], options);
    let asset = compiled.expect("compile").asset.expect("asset").dialogue;
    let mut session = start_scene(&asset, None).expect("start");
    let mut lines = Vec::new();
    let mut waiting = Vec::new();
    loop {
        match next(&asset, &mut session, &answer).expect("next") {
            DialogueEvent::Line(line) => lines.push(line.text),
            DialogueEvent::Effect(effect) => {
                let pauses = effect.mode == EffectMode::Blocking;
                waiting.push(effect);
                if pauses {
                    waiting.iter().for_each(act);
                    let effect = waiting.pop().expect("effect");
                    acknowledge_effect(&mut session, effect.id, EffectAck::Completed)
                        .expect("acknowledge");
                    waiting.clear();
                }
            }
            DialogueEvent::End { .. } => return lines,
            event @ DialogueEvent::Prompt { .. } => panic!("{event:?}"),
        }
    }
}

/// Imports a node with `body`, after declaring what its variables are.
fn node(body: &str) -> ImportReport {
    let source = format!(
        "title: Start\n---\n<<declare $gold = 0>>\n<<declare $price = 0.0>>\n{body}\n===\n"
    );
    let files = [ImportFile::new("a.yarn", "a.recite", &source)];
    import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import")
}

fn details(report: &ImportReport) -> Vec<String> {
    report
        .items
        .iter()
        .filter_map(|item| item.diagnostic.compatibility_message())
        .map(str::to_owned)
        .collect()
}
