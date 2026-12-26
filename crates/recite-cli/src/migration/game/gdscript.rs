use std::fmt::Write;

use recite_core::schema::ParameterDefinition;
use recite_import::VariableValue;

use super::{Calls, Game, OwnCall, OwnCallKind, expression};
use crate::game_code::GameFile;
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::gdscript::{RESERVED_FIELDS, enum_name};
use crate::schema_bindings::names::{
    Language, Scope, condition_type, constant_case, effect_type, quoted, snake_case,
};

/// What the script calls by name, besides its own variables, and `match`, which can't start a
/// statement that changes a variable.
const USED: [&str; 7] = [
    "ack",
    "attach",
    "condition",
    "effect",
    "match",
    "recite",
    "update_text",
];

/// A file for the game's programmers to finish.
pub(super) fn handler(name: &str, call: &OwnCall<'_>) -> GameFile {
    let type_name = format!("DialogueCalls.{}", call.type_name);
    let warning = format!("push_warning(\"{name} isn't written yet\")");
    // Godot frees a handler that only `handle` refers to, but not one that a lambda uses.
    let (handle, attach) = match &call.kind {
        OwnCallKind::Condition(answer) => {
            let (returned, answer) = answer.as_ref().map_or_else(
                || (String::from("bool"), String::from("false")),
                |answer| {
                    let type_name = format!("DialogueCalls.{}", enum_name(answer.type_name));
                    let value = format!("{type_name}.{}", constant_case(answer.code_name));
                    (type_name, value)
                },
            );
            (
                format!(
                    "func handle(_condition: {type_name}) -> {returned}:\n\t{warning}\n\treturn {answer}\n"
                ),
                format!(
                    "\trecite.add_condition(\n\t\t{type_name},\n\
                     \t\tfunc(condition: {type_name}) -> {returned}: return handle(condition)\n\t)\n"
                ),
            )
        }
        OwnCallKind::Effect => (
            format!(
                "func handle(_effect: {type_name}, ack: ReciteAck) -> void:\n\t{warning}\n\tack.complete()\n"
            ),
            format!(
                "\trecite.add_effect(\n\t\t{type_name},\n\
                 \t\tfunc(effect: {type_name}, ack: ReciteAck) -> void: handle(effect, ack)\n\t)\n"
            ),
        ),
    };
    GameFile {
        path: format!("{}/{}.gd", Game::Godot.handlers(), snake_case(name)),
        contents: format!(
            "class_name {name}\nextends RefCounted\n\n\n\
             # TODO: take what this needs in _init, such as your inventory.\n{handle}\n\n\
             ## Call this before you start the dialogue.\n\
             func attach(recite: ReciteDialogueNode) -> void:\n{attach}"
        ),
    }
}

pub(super) fn state(calls: &Calls<'_>) -> Result<String, BindingsError> {
    let taken = RESERVED_FIELDS.split_whitespace().chain(USED);
    let scope = Scope::reserving(Language::GdScript, taken, "part of the script");
    let names = calls.names(scope, snake_case)?;
    let updates_text = calls.shown().next().is_some();

    let mut handlers = String::new();
    for (name, condition, index, access) in calls.variable_conditions() {
        let type_name = condition_type(name, condition);
        let value = argument("condition", &condition.params);
        let answer = expression(access, &names[index], &value, "==");
        let unused = if value.is_empty() { "_" } else { "" };
        let _ = write!(
            handlers,
            "\trecite.add_condition(\n\t\tDialogueCalls.{type_name},\n\
             \t\tfunc({unused}condition: DialogueCalls.{type_name}) -> bool: return {answer}\n\t)\n"
        );
    }
    for (name, effect, index, access) in calls.variable_effects() {
        let type_name = effect_type(name, effect);
        let value = argument("effect", &effect.params);
        let change = expression(access, &names[index], &value, "==");
        let _ = write!(
            handlers,
            "\trecite.add_effect(\n\t\tDialogueCalls.{type_name},\n\
             \t\tfunc(effect: DialogueCalls.{type_name}, ack: ReciteAck) -> void:\n\t\t\t{change}\n"
        );
        if calls.variables[index].is_shown {
            handlers.push_str("\t\t\tupdate_text(recite)\n");
        }
        handlers.push_str("\t\t\tack.complete()\n\t)\n");
    }

    let mut text = String::from(
        "class_name DialogueState\nextends RefCounted\n\
         ## The dialogue's variables. Recite won't change this file again, so edit it as you like. Save these\n\
         ## variables with the player's game.\n\n",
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
