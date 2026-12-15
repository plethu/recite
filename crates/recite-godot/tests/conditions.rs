use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use recite_godot::{AdapterError, AdapterErrorKind, DialogueArgument, ReciteDialogueDriver};
use recite_runtime::ConditionExpectedType;
use recite_runtime::ConditionValue;

use support::{assert_error_code, assert_line, compile_asset, must_ok, output_kinds};

#[test]
fn condition_handlers_receive_structured_arguments() {
    let asset = compile_asset(
        "dialogue/conditions.recite",
        "dialogue/conditions.recitec",
        concat!(
            ":: start default\n",
            ":if trusts(player, \"hazel\", 3, true)\n",
            "  > @n5e277g\n",
            "    Trusted.\n",
            "-> END\n",
        ),
    );
    let calls = Rc::new(RefCell::new(Vec::new()));
    let recorded_calls = Rc::clone(&calls);
    let mut driver = ReciteDialogueDriver::new();
    driver.register_condition("trusts", move |call| {
        recorded_calls.borrow_mut().push((
            call.function().to_owned(),
            call.arguments().collect::<Vec<_>>(),
        ));
        Ok(ConditionValue::Bool(true))
    });

    let outputs = must_ok(driver.start(&asset, None, None));
    assert_eq!(output_kinds(&outputs), ["line", "end"]);
    assert_line(&outputs[0], "n5e277g", "Trusted.");
    assert_eq!(
        calls.borrow().as_slice(),
        [(
            "trusts".to_owned(),
            vec![
                DialogueArgument::Identifier("player".to_owned()),
                DialogueArgument::String("hazel".to_owned()),
                DialogueArgument::Integer(3),
                DialogueArgument::Boolean(true),
            ],
        )]
    );
}

#[test]
fn enum_condition_result_selects_matching_match_arm() {
    let asset = compile_asset(
        "dialogue/enum-condition.recite",
        "dialogue/enum-condition.recitec",
        concat!(
            ":: start default\n",
            ":match mood()\n",
            "  :case calm\n",
            "    > @calm\n",
            "      Calm.\n",
            "  :case _\n",
            "    > @other\n",
            "      Other.\n",
            "-> END\n",
        ),
    );
    let mut driver = ReciteDialogueDriver::new();
    driver.register_condition("mood", |call| {
        assert_eq!(call.expected_type(), ConditionExpectedType::Enum);
        Ok(ConditionValue::EnumVariant("calm".to_owned()))
    });

    let outputs = must_ok(driver.start(&asset, None, None));
    assert_eq!(output_kinds(&outputs), ["line", "end"]);
    assert_line(&outputs[0], "calm", "Calm.");
}

#[test]
fn missing_condition_handler_uses_stable_adapter_error() {
    let asset = compile_asset(
        "dialogue/missing-condition.recite",
        "dialogue/missing-condition.recitec",
        concat!(
            ":: start default\n",
            ":if trusts(player)\n",
            "  > @z7g09z2\n",
            "    Trusted.\n",
            "-> END\n",
        ),
    );
    let mut driver = ReciteDialogueDriver::new();

    assert_error_code(
        driver.start(&asset, None, None),
        "missing_condition_handler_error",
    );
}

#[test]
fn condition_reason_with_recognized_prefix_stays_condition_evaluation_error() {
    let asset = compile_asset(
        "dialogue/condition-error-prefix.recite",
        "dialogue/condition-error-prefix.recitec",
        concat!(
            ":: start default\n",
            ":if ready()\n",
            "  > @ready\n",
            "    Ready.\n",
            "-> END\n",
        ),
    );
    let mut driver = ReciteDialogueDriver::new();
    driver.register_condition("ready", |_| {
        Err(AdapterError::with_detail(
            AdapterErrorKind::ConditionEvaluationFailed,
            "[missing_condition_handler_error] this text is not a category",
        ))
    });

    assert_error_code(
        driver.start(&asset, None, None),
        "condition_evaluation_error",
    );
}

#[test]
fn later_condition_error_rolls_back_outputs_emitted_by_choice() {
    let asset = compile_asset(
        "dialogue/choice-condition-rollback.recite",
        "dialogue/choice-condition-rollback.recitec",
        concat!(
            ":: start default\n",
            "> @prompt\n",
            "  Enter?\n",
            "  ? @enter\n",
            "    Enter.\n",
            "    -> guarded\n",
            ":: guarded\n",
            "> @before\n",
            "  Before condition.\n",
            ":if can_continue(player)\n",
            "  > @after\n",
            "    After condition.\n",
            "-> END\n",
        ),
    );
    let mut driver = ReciteDialogueDriver::new();
    let outputs = must_ok(driver.start(&asset, None, None));
    assert_eq!(output_kinds(&outputs), ["prompt"]);

    assert_error_code(
        driver.select_choice("enter"),
        "missing_condition_handler_error",
    );

    driver.register_condition("can_continue", |_| Ok(ConditionValue::Bool(true)));
    let outputs = must_ok(driver.select_choice("enter"));
    assert_eq!(output_kinds(&outputs), ["line", "line", "end"]);
    assert_line(&outputs[0], "before", "Before condition.");
    assert_line(&outputs[1], "after", "After condition.");
}

#[test]
fn recheck_prompt_applies_conditions_changed_after_the_prompt_arrived() {
    let asset = compile_asset(
        "dialogue/recheck.recite",
        "dialogue/recheck.recitec",
        concat!(
            ":: start default\n",
            "! immediate grant_xp(50)\n",
            "> @gate\n",
            "  The door hums.\n",
            "  ? requires=(level_at_least(2)) @open\n",
            "    Open it.\n",
            "    -> END\n",
            "  ? @leave\n",
            "    Leave.\n",
            "    -> END\n",
        ),
    );
    let level = Rc::new(RefCell::new(1));
    let current = Rc::clone(&level);
    let mut driver = ReciteDialogueDriver::new();
    driver.register_condition("level_at_least", move |_| {
        Ok(ConditionValue::Bool(*current.borrow() >= 2))
    });

    let opening = must_ok(driver.start(&asset, None, None));
    assert_eq!(output_kinds(&opening), ["effect", "prompt"]);
    assert_eq!(open_available(&opening), Some(false));

    *level.borrow_mut() = 2;
    let rechecked = must_ok(driver.recheck_prompt());

    assert_eq!(output_kinds(&rechecked), ["prompt"]);
    assert_eq!(open_available(&rechecked), Some(true));
    assert_eq!(
        output_kinds(&must_ok(driver.select_choice("open"))),
        ["end"]
    );
}

fn open_available(outputs: &[recite_godot::ReciteOutput]) -> Option<bool> {
    outputs.iter().find_map(|output| match output {
        recite_runtime::DialogueEvent::Prompt { choices, .. } => choices
            .iter()
            .find(|choice| choice.id.as_str() == "open")
            .map(|choice| choice.availability.is_available()),
        _ => None,
    })
}
