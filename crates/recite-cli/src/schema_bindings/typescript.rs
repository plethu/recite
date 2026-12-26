//! TypeScript bindings for `@plethu/recite-runtime`, which reads each call's arguments with them.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt::Write;

use recite_core::schema::{
    ConditionReturnType, ParameterDefinition, ProjectSchema, SchemaTypeDefinition,
};

use super::BindingsError;
use super::fields::{self, FieldType};
use super::item::Item;
use super::names::{Language, Scope, camel_case, condition_type, effect_type, pascal_case, quoted};

/// Prettier's default. The module is laid out as Prettier would, so formatting a game's code seldom
/// makes it look out of date.
const LINE_WIDTH: usize = 80;

const HEADER: &str = "// Written by `recite schema bindings`. Change the schema, not this file.\n";

const HANDLERS: &str = "DialogueHandlers";
const MAKE_HANDLERS: &str = "dialogueHandlers";
const SPEAKERS: &str = "Speakers";

pub(crate) const TYPESCRIPT_BOOLEAN: &str = "boolean";
pub(crate) const TYPESCRIPT_NUMBER: &str = "number";
pub(crate) const TYPESCRIPT_STRING: &str = "string";

/// What the module imports from the runtime.
const IMPORTS: [&str; 4] = ["EffectHandler", "Handlers", "bindCondition", "bindEffect"];

/// Members every object has. TypeScript wouldn't notice a missing handler with one of these names.
pub(crate) const OBJECT_MEMBERS: [&str; 7] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

pub(crate) fn typescript(schema: &ProjectSchema) -> Result<String, BindingsError> {
    let mut types = Scope::reserving(
        Language::TypeScript,
        IMPORTS,
        "a name from Recite's runtime",
    );
    types.claim(SPEAKERS.to_owned(), "the list of speakers".into())?;
    for name in [
        Kind::Condition.handlers(),
        Kind::Effect.handlers(),
        HANDLERS,
        MAKE_HANDLERS,
    ] {
        types.claim(name.to_owned(), "the list of handlers".into())?;
    }

    let mut items = Vec::new();
    let enums = enums(schema, &mut types, &mut items)?;
    if !schema.speakers.is_empty() {
        let speakers = schema.speakers.iter().map(|(speaker, definition)| {
            let code_name = definition.code_name.as_deref().unwrap_or(speaker);
            let source = Item::Speaker(speaker.clone());
            (speaker.as_str(), code_name, source)
        });
        items.push(constants(SPEAKERS, speakers)?);
    }

    let mut conditions = Handlers::new(Kind::Condition);
    for (name, condition) in &schema.conditions {
        let code_name = condition.code_name.as_deref().unwrap_or(name);
        let source = Item::Condition(name.clone());
        let type_name = types.claim(condition_type(name, condition), source.clone())?;
        let fields = fields(&source, &condition.params, &enums)?;
        let answer = match &condition.returns {
            ConditionReturnType::Bool => TYPESCRIPT_BOOLEAN,
            ConditionReturnType::Enum(returned) => &enums[returned.as_str()],
        };
        let handler = match fields.as_slice() {
            [] => format!("() => {answer}"),
            _ => format!("(call: {type_name}) => {answer}"),
        };
        items.extend(call(&type_name, &fields));
        conditions.add(name, camel_case(code_name), source, &handler, &fields)?;
    }
    let mut effects = Handlers::new(Kind::Effect);
    for (name, effect) in &schema.effects {
        let code_name = effect.code_name.as_deref().unwrap_or(name);
        let source = Item::Effect(name.clone());
        let type_name = types.claim(effect_type(name, effect), source.clone())?;
        let fields = fields(&source, &effect.params, &enums)?;
        let handler = match fields.as_slice() {
            [] => "EffectHandler".to_owned(),
            _ => format!("EffectHandler<{type_name}>"),
        };
        items.extend(call(&type_name, &fields));
        effects.add(name, camel_case(code_name), source, &handler, &fields)?;
    }

    let used: Vec<_> = [conditions, effects]
        .into_iter()
        .filter(|handlers| !handlers.members.is_empty())
        .collect();
    items.extend(used.iter().map(Handlers::declaration));
    items.push(make_handlers(&used));
    Ok(format!(
        "{HEADER}\n{}\n{}",
        imports(&used),
        items.join("\n")
    ))
}

/// The TypeScript type for each of the schema's, by its name in the schema. `items` gets what
/// declares them.
pub(crate) fn enums<'schema>(
    schema: &'schema ProjectSchema,
    types: &mut Scope,
    items: &mut Vec<String>,
) -> Result<BTreeMap<&'schema str, String>, BindingsError> {
    let mut enums = BTreeMap::new();
    for (name, SchemaTypeDefinition::Enum(definition)) in &schema.types {
        let type_name = types.claim(
            pascal_case(definition.code_name.as_deref().unwrap_or(name)),
            Item::Type(name.clone()),
        )?;
        let values = definition.values.iter().map(|value| {
            let code_name = definition.value_code_names.get(value).unwrap_or(value);
            let source = Item::Value {
                value: value.clone(),
                type_name: name.clone(),
            };
            (value.as_str(), code_name.as_str(), source)
        });
        items.push(constants(&type_name, values)? + &union(&type_name));
        enums.insert(name.as_str(), type_name);
    }
    Ok(enums)
}

/// Only the names the module uses, because TypeScript can be set to refuse the rest.
fn imports(used: &[Handlers]) -> String {
    let kinds = || used.iter().map(|handlers| handlers.kind);
    let functions: Vec<_> = kinds().map(Kind::bind).collect();
    let mut types = vec!["Handlers"];
    if kinds().any(|kind| kind == Kind::Effect) {
        types.insert(0, "EffectHandler");
    }
    let mut text = String::new();
    for (keyword, names) in [("import", functions), ("import type", types)] {
        if !names.is_empty() {
            let names = names.join(", ");
            let _ = writeln!(
                text,
                "{keyword} {{ {names} }} from \"@plethu/recite-runtime\";"
            );
        }
    }
    text
}

/// The function that turns a game's handlers into what the runtime's session takes.
fn make_handlers(used: &[Handlers]) -> String {
    let mut declared = String::new();
    let mut returned = String::new();
    for kind in [Kind::Condition, Kind::Effect] {
        let group = kind.group();
        match used.iter().find(|handlers| handlers.kind == kind) {
            Some(handlers) => {
                let _ = writeln!(declared, "  {group}: {};", kind.handlers());
                let _ = write!(returned, "    {group}: [\n{}    ],\n", handlers.bindings);
            }
            None => {
                let _ = writeln!(returned, "    {group}: [],");
            }
        }
    }
    let (declaration, parameter) = match used {
        [] => (String::new(), String::new()),
        _ => (
            format!("export interface {HANDLERS} {{\n{declared}}}\n\n"),
            format!("handlers: {HANDLERS}"),
        ),
    };
    format!(
        "{declaration}export function {MAKE_HANDLERS}({parameter}): Handlers {{\n  return {{\n{returned}  }};\n}}\n"
    )
}

/// An object holding each value under the name code uses for it.
fn constants<'schema>(
    name: &str,
    values: impl Iterator<Item = (&'schema str, &'schema str, Item)>,
) -> Result<String, BindingsError> {
    let mut scope = Scope::new(Language::TypeScript);
    let mut text = format!("export const {name} = {{\n");
    for (value, code_name, source) in values {
        let member = scope.claim(camel_case(code_name), source)?;
        let _ = writeln!(text, "  {member}: {},", quoted(value));
    }
    Ok(text + "} as const;\n")
}

/// The type of the values in the object called `name`.
fn union(name: &str) -> String {
    let union = format!("(typeof {name})[keyof typeof {name}];");
    let line = format!("export type {name} = {union}\n");
    if line.trim_end().chars().count() > LINE_WIDTH {
        return format!("export type {name} =\n  {union}\n");
    }
    line
}

pub(crate) struct Member<'a> {
    pub(crate) name: String,
    type_name: &'a str,
    read: String,
}

pub(crate) fn fields<'a>(
    owner: &Item,
    parameters: &[ParameterDefinition],
    enums: &'a BTreeMap<&str, String>,
) -> Result<Vec<Member<'a>>, BindingsError> {
    let fields = fields::fields(members(), owner, parameters, camel_case)?;
    let fields = fields.into_iter().enumerate().map(|(index, field)| {
        let (type_name, read) = match field.field_type {
            FieldType::Text => (TYPESCRIPT_STRING, format!("args.string({index})")),
            FieldType::Int => (TYPESCRIPT_NUMBER, format!("args.int({index})")),
            FieldType::Float => (TYPESCRIPT_NUMBER, format!("args.float({index})")),
            FieldType::Bool => (TYPESCRIPT_BOOLEAN, format!("args.bool({index})")),
            FieldType::Enum(name) => {
                let name = enums[name].as_str();
                (name, format!("args.oneOf({index}, {name})"))
            }
        };
        Member {
            name: field.name,
            type_name,
            read,
        }
    });
    Ok(fields.collect())
}

pub(crate) fn members() -> Scope {
    Scope::reserving(
        Language::TypeScript,
        OBJECT_MEMBERS,
        "a member of every JavaScript object",
    )
}

/// The type for a call's arguments, if it takes any.
pub(crate) fn call(type_name: &str, fields: &[Member<'_>]) -> Option<String> {
    if fields.is_empty() {
        return None;
    }
    let mut text = format!("export interface {type_name} {{\n");
    for field in fields {
        let _ = writeln!(text, "  {}: {};", field.name, field.type_name);
    }
    Some(text + "}\n")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Condition,
    Effect,
}

impl Kind {
    const fn handlers(self) -> &'static str {
        match self {
            Self::Condition => "ConditionHandlers",
            Self::Effect => "EffectHandlers",
        }
    }

    const fn bind(self) -> &'static str {
        match self {
            Self::Condition => "bindCondition",
            Self::Effect => "bindEffect",
        }
    }

    const fn group(self) -> &'static str {
        match self {
            Self::Condition => "conditions",
            Self::Effect => "effects",
        }
    }
}

/// The handlers a game gives for every effect, or for every condition.
struct Handlers {
    kind: Kind,
    scope: Scope,
    members: String,
    bindings: String,
}

impl Handlers {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            scope: members(),
            members: String::new(),
            bindings: String::new(),
        }
    }

    fn add(
        &mut self,
        name: &str,
        member: String,
        source: Item,
        handler: &str,
        fields: &[Member<'_>],
    ) -> Result<(), BindingsError> {
        let member = self.scope.claim(member, source)?;
        let _ = writeln!(self.members, "  {member}: {handler};");
        let mut read = String::from("() => undefined");
        if !fields.is_empty() {
            read = String::from("(args) => ({\n");
            for field in fields {
                let _ = writeln!(read, "          {}: {},", field.name, field.read);
            }
            read.push_str("        })");
        }
        let group = self.kind.group();
        let _ = write!(
            self.bindings,
            "      {}({{\n        name: {},\n        count: {},\n        read: {read},\n        \
             handler: handlers.{group}.{member},\n        owner: handlers.{group},\n      }}),\n",
            self.kind.bind(),
            quoted(name),
            fields.len(),
        );
        Ok(())
    }

    fn declaration(&self) -> String {
        format!(
            "export interface {} {{\n{}}}\n",
            self.kind.handlers(),
            self.members
        )
    }
}
