use std::fmt::Write;

use recite_core::schema::ParameterDefinition;
use recite_import::VariableValue;

use super::{Calls, expression};
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::gdscript::{RESERVED_FIELDS, enum_name};
use crate::schema_bindings::names::{
    Language, Scope, condition_type, constant_case, effect_type, quoted, snake_case,
};

/// What the script calls by name, besides its own variables, and `match`, which can't start a
/// statement that changes a variable.
const USED: [&str; 9] = [
    "ack",
    "attach",
    "called",
    "condition",
    "effect",
    "match",
    "recite",
    "todo",
    "update_text",
];

pub(super) fn state(calls: &Calls<'_>) -> Result<String, BindingsError> {
    let taken = RESERVED_FIELDS.split_whitespace().chain(USED);
    let scope = Scope::reserving(Language::GdScript, taken, "part of the script");
    let names = calls.names(scope, snake_case)?;
    let updates_text = calls.shown().next().is_some();

    let mut handlers = String::new();
    for (name, condition) in calls.conditions() {
        let type_name = condition_type(name, condition);
        let _ = write!(
            handlers,
            "\trecite.add_condition(\n\t\tDialogueCalls.{type_name},\n"
        );
        if let Some((index, access)) = calls.of(name) {
            let value = argument("condition", &condition.params);
            let answer = expression(access, &names[index], &value, "==");
            let unused = if value.is_empty() { "_" } else { "" };
            let _ = write!(
                handlers,
                "\t\tfunc({unused}condition: DialogueCalls.{type_name}) -> bool: return {answer}\n\t)\n"
            );
            continue;
        }
        let (returned, answer) = calls.answer(condition).map_or_else(
            || (String::from("bool"), String::from("false")),
            |(type_name, value)| {
                let type_name = format!("DialogueCalls.{}", enum_name(type_name));
                let answer = format!("{type_name}.{}", constant_case(value));
                (type_name, answer)
            },
        );
        let _ = write!(
            handlers,
            "\t\t# TODO: answer `{name}` from your game.\n\
             \t\tfunc(_condition: DialogueCalls.{type_name}) -> {returned}:\n\t\t\ttodo({})\n\t\t\treturn {answer}\n\t)\n",
            quoted(name)
        );
    }
    for (name, effect) in calls.effects() {
        let type_name = effect_type(name, effect);
        let _ = write!(
            handlers,
            "\trecite.add_effect(\n\t\tDialogueCalls.{type_name},\n"
        );
        if let Some((index, access)) = calls.of(name) {
            let value = argument("effect", &effect.params);
            let change = expression(access, &names[index], &value, "==");
            let _ = write!(
                handlers,
                "\t\tfunc(effect: DialogueCalls.{type_name}, ack: ReciteAck) -> void:\n\t\t\t{change}\n"
            );
            if calls.variables[index].is_shown {
                handlers.push_str("\t\t\tupdate_text(recite)\n");
            }
        } else {
            let _ = write!(
                handlers,
                "\t\t# TODO: do `{name}` in your game.\n\
                 \t\tfunc(_effect: DialogueCalls.{type_name}, ack: ReciteAck) -> void:\n\t\t\ttodo({})\n",
                quoted(name)
            );
        }
        handlers.push_str("\t\t\tack.complete()\n\t)\n");
    }

    let mut text = String::from(
        "class_name DialogueState\nextends RefCounted\n\
         ## The dialogue's variables, and what its conditions and effects do. Recite won't change this file\n\
         ## again, so edit it as you like. Save these variables with the player's game.\n\n",
    );
    for (name, variable) in names.iter().zip(calls.variables) {
        let _ = writeln!(text, "var {name} := {}", literal(&variable.starting_value));
    }
    if !names.is_empty() {
        text.push_str("\n\n");
    }
    let _ = write!(
        text,
        "## Call this before you start the dialogue.\n\
         func attach(recite: ReciteDialogueNode) -> void:\n{handlers}"
    );
    if updates_text {
        text.push_str(
            "\tupdate_text(recite)\n\n\n\
             ## Call this when your game changes a variable that the dialogue shows.\n\
             func update_text(recite: ReciteDialogueNode) -> void:\n\
             \trecite.set_interpolation_values({\n",
        );
        for (index, variable) in calls.shown() {
            let _ = writeln!(text, "\t\t{}: {},", quoted(&variable.name), names[index]);
        }
        text.push_str("\t})\n");
    }
    if calls.gaps() > 0 {
        text.push_str(
            "\n\nfunc todo(called: String) -> void:\n\
             \tpush_warning(\"The dialogue used %s, which dialogue_state.gd doesn't do yet.\" % called)\n",
        );
    }
    Ok(text)
}

fn argument(owner: &str, parameters: &[ParameterDefinition]) -> String {
    parameters.first().map_or_else(String::new, |parameter| {
        let name = parameter.code_name.as_deref().unwrap_or(&parameter.name);
        format!("{owner}.{}", snake_case(name))
    })
}

fn literal(value: &VariableValue) -> String {
    match value {
        VariableValue::Text(text) => quoted(text),
        VariableValue::Integer(integer) => integer.to_string(),
        VariableValue::Boolean(boolean) => boolean.to_string(),
        VariableValue::Float(float) => float.clone(),
    }
}
