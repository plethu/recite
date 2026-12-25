use std::fmt::Write;

use recite_core::schema::ParameterDefinition;
use recite_import::VariableValue;

use super::{Calls, expression};
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::csharp::OBJECT_MEMBERS;
use crate::schema_bindings::names::{
    Language, Scope, condition_type, effect_type, pascal_case, quoted,
};

/// What the class calls by name, besides its own members.
const USED: [&str; 6] = [
    "Attach",
    "Debug",
    "DialogueState",
    "ReciteInterpolationValue",
    "Todo",
    "UpdateText",
];

pub(super) fn state(calls: &Calls<'_>) -> Result<String, BindingsError> {
    let answers = calls
        .conditions()
        .filter_map(|(_, condition)| calls.answer(condition))
        .map(|(type_name, _)| pascal_case(type_name))
        .collect::<Vec<_>>();
    let taken = OBJECT_MEMBERS
        .into_iter()
        .chain(USED)
        .chain(answers.iter().map(String::as_str));
    let scope = Scope::reserving(Language::CSharp, taken, "part of the class");
    let names = calls.names(scope, pascal_case)?;
    let updates_text = calls.shown().next().is_some();

    let mut handlers = String::new();
    for (name, condition) in calls.conditions() {
        let type_name = condition_type(name, condition);
        if let Some((index, access)) = calls.of(name) {
            let value = argument("condition", &condition.params);
            let answer = expression(access, &names[index], &value, "==");
            let _ = writeln!(
                handlers,
                "        runner.AddCondition(({type_name} condition) => {answer});"
            );
            continue;
        }
        let answer = calls.answer(condition).map_or_else(
            || String::from("false"),
            |(type_name, value)| format!("{}.{}", pascal_case(type_name), pascal_case(value)),
        );
        let _ = write!(
            handlers,
            "        // TODO: answer `{name}` from your game.\n        \
             runner.AddCondition(({type_name} condition) =>\n        {{\n            Todo({});\n            \
             return {answer};\n        }});\n",
            quoted(name)
        );
    }
    for (name, effect) in calls.effects() {
        let known = calls.of(name);
        if known.is_none() {
            let _ = writeln!(handlers, "        // TODO: do `{name}` in your game.");
        }
        let _ = write!(
            handlers,
            "        runner.AddEffect(({} effect, ReciteAck ack) =>\n        {{\n",
            effect_type(name, effect)
        );
        match known {
            Some((index, access)) => {
                let value = argument("effect", &effect.params);
                let change = expression(access, &names[index], &value, "==");
                let _ = writeln!(handlers, "            {change};");
                if calls.variables[index].is_shown {
                    handlers.push_str("            UpdateText(runner);\n");
                }
            }
            None => {
                let _ = writeln!(handlers, "            Todo({});", quoted(name));
            }
        }
        handlers.push_str("            ack.Complete();\n        });\n");
    }

    let mut text = String::from(
        "using System;\nusing Recite.Unity;\nusing Recite.Unity.GameObjects;\nusing UnityEngine;\n\n\
         /// <summary>\n/// The dialogue's variables, and what its conditions and effects do. Recite won't change this\n\
         /// file again, so edit it as you like. Save these variables with the player's game.\n/// </summary>\n\
         [Serializable]\npublic sealed class DialogueState\n{\n",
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
    if calls.gaps() > 0 {
        text.push_str(
            "\n    private static void Todo(string name) =>\n        \
             Debug.LogWarning(\"The dialogue used \" + name + \", which DialogueState.cs doesn't do yet.\");\n",
        );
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
