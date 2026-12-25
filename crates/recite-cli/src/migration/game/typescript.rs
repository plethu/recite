use std::fmt::Write;

use recite_core::schema::ParameterDefinition;
use recite_import::VariableValue;

use super::{Calls, expression};
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::names::{Language, Scope, camel_case, pascal_case, quoted};
use crate::schema_bindings::typescript::OBJECT_MEMBERS;

pub(super) fn state(calls: &Calls<'_>) -> Result<String, BindingsError> {
    let taken = OBJECT_MEMBERS.into_iter().chain(["attach", "updateText"]);
    let scope = Scope::reserving(Language::TypeScript, taken, "part of the class");
    let names = calls.names(scope, camel_case)?;
    let updates_text = calls.shown().next().is_some();
    let mut answers = Vec::new();

    let mut handlers = String::new();
    let mut conditions = calls.conditions().peekable();
    if conditions.peek().is_some() {
        handlers.push_str("        conditions: {\n");
        for (name, condition) in conditions {
            let member = camel_case(condition.code_name.as_deref().unwrap_or(name));
            if let Some((index, access)) = calls.of(name) {
                let (parameter, value) = argument(&condition.params);
                let variable = format!("this.{}", names[index]);
                let answer = expression(access, &variable, &value, "===");
                let _ = writeln!(handlers, "          {member}: ({parameter}) => {answer},");
                continue;
            }
            let answer = match calls.answer(condition) {
                Some((type_name, value)) => {
                    let type_name = pascal_case(type_name);
                    let answer = format!("{type_name}.{}", camel_case(value));
                    answers.push(type_name);
                    answer
                }
                None => String::from("false"),
            };
            let _ = write!(
                handlers,
                "          // TODO: answer `{name}` from your game.\n          {member}: () => {{\n            \
                 todo({});\n            return {answer};\n          }},\n",
                quoted(name)
            );
        }
        handlers.push_str("        },\n");
    }
    let mut effects = calls.effects().peekable();
    if effects.peek().is_some() {
        handlers.push_str("        effects: {\n");
        for (name, effect) in effects {
            let member = camel_case(effect.code_name.as_deref().unwrap_or(name));
            let Some((index, access)) = calls.of(name) else {
                let _ = write!(
                    handlers,
                    "          // TODO: do `{name}` in your game.\n          {member}: () => todo({}),\n",
                    quoted(name)
                );
                continue;
            };
            let (parameter, value) = argument(&effect.params);
            let change = expression(access, &format!("this.{}", names[index]), &value, "===");
            let _ = write!(
                handlers,
                "          {member}: ({parameter}) => {{\n            {change};\n"
            );
            if calls.variables[index].is_shown {
                handlers.push_str("            this.updateText(session);\n");
            }
            handlers.push_str("          },\n");
        }
        handlers.push_str("        },\n");
    }

    let mut text = String::from("import type { Session } from \"@plethu/recite-runtime\";\n\n");
    if !handlers.is_empty() {
        answers.push("dialogueHandlers".to_owned());
        answers.sort();
        answers.dedup();
        let _ = writeln!(
            text,
            "import {{ {} }} from \"./dialogue-calls\";\n",
            answers.join(", ")
        );
    }
    text.push_str(
        "/**\n * The dialogue's variables, and what its conditions and effects do. Recite won't change this file\n \
         * again, so edit it as you like. Save these variables with the player's game.\n */\n\
         export class DialogueState {\n",
    );
    for (name, variable) in names.iter().zip(calls.variables) {
        let _ = writeln!(text, "  {name} = {};", literal(&variable.starting_value));
    }
    if !names.is_empty() {
        text.push('\n');
    }
    text.push_str(
        "  /** Call this before you start the dialogue. */\n  attach(session: Session): void {\n",
    );
    if !handlers.is_empty() {
        let _ = write!(
            text,
            "    session.addHandlers(\n      dialogueHandlers({{\n{handlers}      }}),\n    );\n"
        );
    }
    if updates_text {
        text.push_str("    this.updateText(session);\n");
    }
    text.push_str("  }\n");
    if updates_text {
        text.push_str(
            "\n  /** Call this when your game changes a variable that the dialogue shows. */\n  \
             updateText(session: Session): void {\n    session.setValues({\n",
        );
        for (index, variable) in calls.shown() {
            let _ = writeln!(text, "      {}: this.{},", variable.name, names[index]);
        }
        text.push_str("    });\n  }\n");
    }
    text.push_str("}\n");
    if calls.gaps() > 0 {
        text.push_str(
            "\nfunction todo(name: string): void {\n  \
             console.warn(`The dialogue used ${name}, which dialogue-state.ts doesn't do yet.`);\n}\n",
        );
    }
    Ok(text)
}

/// How a handler takes its argument, and what it's called there.
fn argument(parameters: &[ParameterDefinition]) -> (String, String) {
    let Some(parameter) = parameters.first() else {
        return (String::new(), String::new());
    };
    let name = camel_case(parameter.code_name.as_deref().unwrap_or(&parameter.name));
    (format!("{{ {name} }}"), name)
}

fn literal(value: &VariableValue) -> String {
    match value {
        VariableValue::Text(text) => quoted(text),
        VariableValue::Integer(integer) => integer.to_string(),
        VariableValue::Boolean(boolean) => boolean.to_string(),
        VariableValue::Float(float) => float.trim_end_matches(".0").to_owned(),
    }
}
