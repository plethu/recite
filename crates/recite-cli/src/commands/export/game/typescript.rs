//! TypeScript for inkjs, which connects groups of handlers to a story.
use std::fmt::Write;

use recite_core::ast::InterpolationType;
use recite_core::schema::ConditionReturnType;

use super::{Dialogue, GameCode, GameFile, HandlerNames};
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::item::Item;
use crate::schema_bindings::names::{Language, Scope, camel_case, quoted, snake_case};
use crate::schema_bindings::typescript::{
    Member, TYPESCRIPT_BOOLEAN, TYPESCRIPT_NUMBER, TYPESCRIPT_STRING, call, enums, fields, members,
};

const BINDINGS: &str = "game/dialogue-bindings.ts";

const USED_NAMES: [&str; 7] = [
    "ConditionHandlers",
    "DialogueHandlers",
    "DialogueValues",
    "EffectHandlers",
    "Story",
    "bindDialogue",
    "setDialogueValues",
];

/// The handlers for every effect, or for every condition.
struct Group {
    /// Its name in `DialogueHandlers`.
    name: &'static str,
    interface: &'static str,
    scope: Scope,
    members: String,
    connections: String,
}

impl Group {
    fn new(name: &'static str, interface: &'static str) -> Self {
        Self {
            name,
            interface,
            scope: members(),
            members: String::new(),
            connections: String::new(),
        }
    }

    /// Adds a member that takes `fields`, and gives its name.
    fn add(
        &mut self,
        code_name: &str,
        source: Item,
        type_name: &str,
        fields: &[Member<'_>],
        returns: &str,
    ) -> Result<String, BindingsError> {
        let member = self.scope.claim(camel_case(code_name), source)?;
        let parameter = match fields {
            [] => String::new(),
            _ => format!("call: {type_name}"),
        };
        let _ = writeln!(self.members, "  {member}({parameter}): {returns};");
        Ok(member)
    }

    fn connect(&mut self, exported_name: &str, member: &str, fields: &[Member<'_>], returns: bool) {
        let passed = fields
            .iter()
            .enumerate()
            .map(|(index, field)| format!("{}: args[{index}]", field.name))
            .collect::<Vec<_>>()
            .join(", ");
        let (parameters, passed) = match fields {
            [] => ("", passed),
            _ => ("...args", format!("{{ {passed} }}")),
        };
        let call = format!("handlers.{}.{member}({passed})", self.name);
        // Ink can't use anything that an effect's handler returns, such as a promise.
        let body = if returns {
            call
        } else {
            format!("{{\n    {call};\n  }}")
        };
        let _ = writeln!(
            self.connections,
            "  story.BindExternalFunction({}, ({parameters}) => {body});",
            quoted(exported_name)
        );
    }

    /// A file for the game's programmers to finish.
    fn handler(&self, name: &str, member: &str) -> GameFile {
        let file = snake_case(name).replace('_', "-");
        let function = camel_case(name);
        let interface = self.interface;
        GameFile {
            path: format!("game/handlers/{file}.ts"),
            contents: format!(
                "import type {{ {interface} }} from \"../dialogue-bindings\";\n\n\
                 // TODO: take what this needs as a parameter, such as your inventory.\n\
                 export function {function}(): Pick<{interface}, {}> {{\n  return {{\n    \
                 {member}() {{\n      throw new Error({});\n    }},\n  }};\n}}\n",
                quoted(member),
                quoted(&format!("{function} isn't written yet")),
            ),
        }
    }
}

pub(super) fn code(dialogue: &Dialogue<'_>) -> Result<GameCode, BindingsError> {
    let mut types = Scope::reserving(Language::TypeScript, USED_NAMES, "a name the file uses");
    let mut items = Vec::new();
    let enums = enums(dialogue.schema, &mut types, &mut items)?;
    if !dialogue.has_calls() {
        items.clear();
    }
    let mut names = HandlerNames::default();
    let mut handlers = Vec::new();

    let mut effects = Group::new("effects", "EffectHandlers");
    for effect in &dialogue.effects {
        let type_name = types.claim(effect.type_name(), effect.item())?;
        let fields = fields(&effect.item(), &effect.definition.params, &enums)?;
        items.extend(call(&type_name, &fields));
        let member = effects.add(
            effect.code_name(),
            effect.item(),
            &type_name,
            &fields,
            "void",
        )?;
        effects.connect(effect.exported_name, &member, &fields, false);
        handlers.push(effects.handler(&names.claim(effect.code_name(), &type_name), &member));
    }
    let mut conditions = Group::new("conditions", "ConditionHandlers");
    for condition in &dialogue.conditions {
        let type_name = types.claim(condition.type_name(), condition.item())?;
        let fields = fields(&condition.item(), &condition.definition.params, &enums)?;
        items.extend(call(&type_name, &fields));
        let answer = match &condition.definition.returns {
            ConditionReturnType::Bool => TYPESCRIPT_BOOLEAN,
            ConditionReturnType::Enum(name) => &enums[name.as_str()],
        };
        let code_name = condition.code_name();
        let member = conditions.add(code_name, condition.item(), &type_name, &fields, answer)?;
        conditions.connect(condition.exported_name, &member, &fields, true);
        handlers.push(conditions.handler(&names.claim(code_name, &type_name), &member));
    }

    let used = [effects, conditions];
    let used = || used.iter().filter(|group| !group.members.is_empty());
    items.extend(used().map(|group| {
        format!(
            "export interface {} {{\n{}}}\n",
            group.interface, group.members
        )
    }));
    if dialogue.has_calls() {
        items.push(bind(&used().collect::<Vec<_>>()));
    }
    if !dialogue.values.is_empty() {
        items.push(dialogue_values(dialogue)?);
    }
    Ok(GameCode {
        bindings: GameFile {
            path: BINDINGS.to_owned(),
            contents: format!(
                "// Written by `recite export`. To change it, export the dialogue again.\n\n\
                 import type {{ Story }} from \"inkjs\";\n\n{}",
                items.join("\n")
            ),
        },
        handlers,
    })
}

fn bind(groups: &[&Group]) -> String {
    let mut text = String::from("export interface DialogueHandlers {\n");
    for group in groups {
        let _ = writeln!(text, "  {}: {};", group.name, group.interface);
    }
    text.push_str(
        "}\n\n/** Call this before you start the story. */\nexport function bindDialogue(\n  \
         story: Story,\n  handlers: DialogueHandlers,\n): void {\n",
    );
    for group in groups {
        text.push_str(&group.connections);
    }
    text + "}\n"
}

/// What the dialogue shows from the game, and the function that sets it.
fn dialogue_values(dialogue: &Dialogue<'_>) -> Result<String, BindingsError> {
    let names = dialogue.value_names(members(), camel_case)?;
    let mut text = String::from(
        "/** What the dialogue shows from your game. */\nexport interface DialogueValues {\n",
    );
    let mut set = String::new();
    for (name, value) in names.iter().zip(dialogue.values) {
        let value_type = match value.value_type {
            InterpolationType::String => TYPESCRIPT_STRING,
            InterpolationType::Integer | InterpolationType::Float => TYPESCRIPT_NUMBER,
            InterpolationType::Boolean => TYPESCRIPT_BOOLEAN,
        };
        let _ = writeln!(text, "  {name}: {value_type};");
        let _ = write!(
            set,
            "  if (values.{name} !== undefined) {{\n    story.variablesState[{}] = values.{name};\n  }}\n",
            quoted(&value.exported_name)
        );
    }
    let _ = write!(
        text,
        "}}\n\n/** Call this before you start the story, and after a value changes. */\n\
         export function setDialogueValues(\n  story: Story,\n  values: Partial<DialogueValues>,\n): void {{\n{set}}}\n"
    );
    Ok(text)
}
