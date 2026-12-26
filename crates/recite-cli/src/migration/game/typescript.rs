use std::fmt::Write;

use recite_core::schema::ParameterDefinition;
use recite_import::VariableValue;

use super::{Calls, OwnCall, OwnCallKind, expression};
use crate::game_code::{GameFile, TypeScriptHandler};
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::names::{Language, Scope, camel_case, quoted};
use crate::schema_bindings::typescript::OBJECT_MEMBERS;

/// A file for the game's programmers to finish.
pub(super) fn handler(name: &str, call: &OwnCall<'_>) -> GameFile {
    let member = camel_case(call.code_name);
    let handler = TypeScriptHandler {
        name,
        member: &member,
        interface: match call.kind {
            OwnCallKind::Condition(_) => "ConditionHandlers",
            OwnCallKind::Effect => "EffectHandlers",
        },
        module: "dialogue-calls",
    };
    handler.file(|unwritten| {
        let warning = format!("console.warn({unwritten});");
        match &call.kind {
            OwnCallKind::Condition(None) => vec![warning, String::from("return false;")],
            OwnCallKind::Condition(Some(answer)) => {
                vec![warning, format!("return {};", quoted(answer.value))]
            }
            OwnCallKind::Effect => vec![warning],
        }
    })
}

/// The members of an object that `dialogueHandlers` takes.
struct Members {
    /// Its name there.
    group: &'static str,
    interface: &'static str,
    names: Vec<String>,
    text: String,
    /// Whether some of the members come from the game.
    are_shared: bool,
}

impl Members {
    fn new(group: &'static str, interface: &'static str) -> Self {
        Self {
            group,
            interface,
            names: Vec::new(),
            text: String::new(),
            are_shared: false,
        }
    }

    fn add(&mut self, name: &str, function: &str) {
        let _ = writeln!(self.text, "          {name}: {function},");
        self.names.push(quoted(name));
    }

    /// The object, which is left out when it has no members.
    fn passed(&self) -> String {
        let group = self.group;
        match (self.names.is_empty(), self.are_shared) {
            (true, false) => String::new(),
            (true, true) => format!("        {group}: game.{group},\n"),
            (false, is_shared) => {
                let rest = if is_shared {
                    format!("          ...game.{group},\n")
                } else {
                    String::new()
                };
                format!("        {group}: {{\n{rest}{}        }},\n", self.text)
            }
        }
    }

    /// The type of the members that come from the game. It names the others, so a call that's new
    /// in the dialogue is an error until the game handles it.
    fn rest(&self) -> Option<String> {
        let Self {
            group, interface, ..
        } = self;
        if !self.are_shared {
            return None;
        }
        Some(if self.names.is_empty() {
            format!("  {group}: calls.{interface};\n")
        } else {
            let names = self.names.join(" | ");
            format!("  {group}: Omit<\n    calls.{interface},\n    {names}\n  >;\n")
        })
    }
}

pub(super) fn state(calls: &Calls<'_>) -> Result<String, BindingsError> {
    let taken = OBJECT_MEMBERS.into_iter().chain(["attach", "updateText"]);
    let scope = Scope::reserving(Language::TypeScript, taken, "part of the class");
    let names = calls.names(scope, camel_case)?;
    let updates_text = calls.shown().next().is_some();

    let own = calls.own();
    let mut conditions = Members::new("conditions", "ConditionHandlers");
    for (name, condition, index, access) in calls.variable_conditions() {
        let member = camel_case(condition.code_name.as_deref().unwrap_or(name));
        let (parameter, value) = argument(&condition.params);
        let variable = format!("this.{}", names[index]);
        let answer = expression(access, &variable, &value, "===");
        conditions.add(&member, &format!("({parameter}) => {answer}"));
    }
    let mut effects = Members::new("effects", "EffectHandlers");
    for (name, effect, index, access) in calls.variable_effects() {
        let member = camel_case(effect.code_name.as_deref().unwrap_or(name));
        let (parameter, value) = argument(&effect.params);
        let change = expression(access, &format!("this.{}", names[index]), &value, "===");
        let updates = if calls.variables[index].is_shown {
            "            this.updateText(session);\n"
        } else {
            ""
        };
        effects.add(
            &member,
            &format!("({parameter}) => {{\n            {change};\n{updates}          }}"),
        );
    }
    for call in &own {
        match call.kind {
            OwnCallKind::Condition(_) => conditions.are_shared = true,
            OwnCallKind::Effect => effects.are_shared = true,
        }
    }
    let groups = [conditions, effects];
    let handlers = groups.iter().map(Members::passed).collect::<String>();
    let game = groups.iter().filter_map(Members::rest).collect::<String>();

    let mut text = String::from("import type { Session } from \"@plethu/recite-runtime\";\n\n");
    if !handlers.is_empty() {
        text.push_str("import * as calls from \"./dialogue-calls\";\n\n");
    }
    if !game.is_empty() {
        let _ = write!(
            text,
            "/** What only your game can do, from the functions in `handlers`. */\n\
             export interface GameHandlers {{\n{game}}}\n\n"
        );
    }
    text.push_str(
        "/**\n * The dialogue's variables. Recite won't change this file again, so edit it as you like. Save these\n \
         * variables with the player's game.\n */\n\
         export class DialogueState {\n",
    );
    for (name, variable) in names.iter().zip(calls.variables) {
        let _ = writeln!(text, "  {name} = {};", literal(&variable.starting_value));
    }
    if !names.is_empty() {
        text.push('\n');
    }
    let parameter = if game.is_empty() {
        ""
    } else {
        ", game: GameHandlers"
    };
    let _ = write!(
        text,
        "  /** Call this before you start the dialogue. */\n  attach(session: Session{parameter}): void {{\n"
    );
    if !handlers.is_empty() {
        let _ = write!(
            text,
            "    session.addHandlers(\n      calls.dialogueHandlers({{\n{handlers}      }}),\n    );\n"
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
