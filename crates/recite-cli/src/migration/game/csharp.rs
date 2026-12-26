use std::fmt::Write;

use recite_core::schema::ParameterDefinition;
use recite_import::VariableValue;

use super::{Calls, Game, OwnCall, OwnCallKind, expression};
use crate::game_code::GameFile;
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::csharp::OBJECT_MEMBERS;
use crate::schema_bindings::names::{
    Language, Scope, condition_type, effect_type, pascal_case, quoted,
};

/// What the class calls by name, besides its own members.
const USED: [&str; 6] = [
    "Attach",
    "DialogueCalls",
    "DialogueHandlers",
    "DialogueState",
    "ReciteInterpolationValue",
    "UpdateText",
];

/// What every handler implements, so a game can connect them all in one loop.
pub(super) const INTERFACE: &str = "IDialogueHandler";

pub(super) fn interface() -> GameFile {
    GameFile {
        path: format!("{}/{INTERFACE}.cs", Game::Unity.handlers()),
        contents: format!(
            "using Recite.Unity.GameObjects;\n\nnamespace DialogueHandlers\n{{\n    public interface {INTERFACE}\n    {{\n        \
             /// <summary>Call this from Start, before you start the dialogue.</summary>\n        \
             void Attach(ReciteDialogueRunner runner);\n    }}\n}}\n"
        ),
    }
}

/// A file for the game's programmers to finish.
pub(super) fn handler(name: &str, call: &OwnCall<'_>) -> GameFile {
    let type_name = format!("DialogueCalls.{}", call.type_name);
    let warning = format!("Debug.LogWarning(\"{name} isn't written yet\");");
    let (used, handle, attach) = match &call.kind {
        OwnCallKind::Condition(answer) => {
            let (returned, answer) = answer.as_ref().map_or_else(
                || (String::from("bool"), String::from("false")),
                |answer| {
                    let type_name = format!("DialogueCalls.{}", pascal_case(answer.type_name));
                    let value = format!("{type_name}.{}", pascal_case(answer.code_name));
                    (type_name, value)
                },
            );
            (
                "",
                format!(
                    "public {returned} Handle({type_name} condition)\n        {{\n            {warning}\n            \
                     return {answer};\n        }}"
                ),
                format!("runner.AddCondition<{type_name}, {returned}>(Handle)"),
            )
        }
        OwnCallKind::Effect => (
            "using Recite.Unity;\n",
            format!(
                "public void Handle({type_name} effect, ReciteAck ack)\n        {{\n            {warning}\n            \
                 ack.Complete();\n        }}"
            ),
            format!("runner.AddEffect<{type_name}>(Handle)"),
        ),
    };
    GameFile {
        path: format!("{}/{name}.cs", Game::Unity.handlers()),
        contents: format!(
            "{used}using Recite.Unity.GameObjects;\nusing UnityEngine;\n\nnamespace DialogueHandlers\n{{\n    \
             public sealed class {name} : {INTERFACE}\n    {{\n        \
             // TODO: take what this needs in the constructor, such as your inventory.\n        \
             {handle}\n\n        \
             public void Attach(ReciteDialogueRunner runner) =>\n            {attach};\n    }}\n}}\n"
        ),
    }
}

pub(super) fn state(calls: &Calls<'_>) -> Result<String, BindingsError> {
    let taken = OBJECT_MEMBERS.into_iter().chain(USED);
    let scope = Scope::reserving(Language::CSharp, taken, "part of the class");
    let names = calls.names(scope, pascal_case)?;
    let updates_text = calls.shown().next().is_some();

    let mut handlers = String::new();
    for (name, condition, index, access) in calls.variable_conditions() {
        let type_name = condition_type(name, condition);
        let value = argument("condition", &condition.params);
        let answer = expression(access, &names[index], &value, "==");
        let _ = writeln!(
            handlers,
            "        runner.AddCondition((DialogueCalls.{type_name} condition) => {answer});"
        );
    }
    for (name, effect, index, access) in calls.variable_effects() {
        let value = argument("effect", &effect.params);
        let change = expression(access, &names[index], &value, "==");
        let _ = write!(
            handlers,
            "        runner.AddEffect((DialogueCalls.{} effect, ReciteAck ack) =>\n        {{\n            {change};\n",
            effect_type(name, effect)
        );
        if calls.variables[index].is_shown {
            handlers.push_str("            UpdateText(runner);\n");
        }
        handlers.push_str("            ack.Complete();\n        });\n");
    }

    let (used, implements) = if calls.own().is_empty() {
        ("", String::new())
    } else {
        ("using DialogueHandlers;\n", format!(" : {INTERFACE}"))
    };
    let mut text = format!(
        "using System;\n{used}using Recite.Unity;\nusing Recite.Unity.GameObjects;\n\n\
         /// <summary>\n/// The dialogue's variables. Recite won't change this file again, so edit it as you like. Save\n\
         /// these variables with the player's game.\n/// </summary>\n\
         [Serializable]\npublic sealed class DialogueState{implements}\n{{\n"
    );
    for (name, variable) in names.iter().zip(calls.variables) {
        let (type_name, value) = literal(&variable.starting_value);
        let _ = writeln!(text, "    public {type_name} {name} = {value};");
    }
    if !names.is_empty() {
        text.push('\n');
    }
    let _ = write!(
        text,
        "    /// <summary>Call this from Start, before you start the dialogue.</summary>\n    \
         public void Attach(ReciteDialogueRunner runner)\n    {{\n{handlers}"
    );
    if updates_text {
        text.push_str("        UpdateText(runner);\n");
    }
    text.push_str("    }\n");
    if updates_text {
        text.push_str(
            "\n    /// <summary>Call this when your game changes a variable that the dialogue shows.</summary>\n    \
             public void UpdateText(ReciteDialogueRunner runner)\n    {\n        \
             runner.Service.SetInterpolationValues(new[]\n        {\n",
        );
        for (index, variable) in calls.shown() {
            let _ = writeln!(
                text,
                "            ReciteInterpolationValue.{}({}, {}),",
                constructor(&variable.starting_value),
                quoted(&variable.name),
                names[index]
            );
        }
        text.push_str("        });\n    }\n");
    }
    Ok(text + "}\n")
}

fn argument(owner: &str, parameters: &[ParameterDefinition]) -> String {
    parameters.first().map_or_else(String::new, |parameter| {
        let name = parameter.code_name.as_deref().unwrap_or(&parameter.name);
        format!("{owner}.{}", pascal_case(name))
    })
}

fn literal(value: &VariableValue) -> (&'static str, String) {
    match value {
        VariableValue::Text(text) => ("string", quoted(text)),
        VariableValue::Integer(integer) => ("long", integer.to_string()),
        VariableValue::Boolean(boolean) => ("bool", boolean.to_string()),
        VariableValue::Float(float) => ("double", float.clone()),
    }
}

fn constructor(value: &VariableValue) -> &'static str {
    match value {
        VariableValue::Text(_) => "String",
        VariableValue::Integer(_) => "Integer",
        VariableValue::Float(_) => "Float",
        VariableValue::Boolean(_) => "Boolean",
    }
}
