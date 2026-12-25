//! GDScript bindings for the Godot addon, which reads each type's constants to fill in its fields.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use recite_core::schema::{
    ConditionReturnType, ParameterDefinition, ProjectSchema, SchemaTypeDefinition, SchemaTypeRef,
};

use super::BindingsError;
use super::item::Item;
use super::names::{
    Language, Scope, condition_type, constant_case, effect_type, pascal_case, quoted, snake_case,
    stable_number,
};

const HEADER: &str = "# Written by `recite schema bindings`. Change the schema, not this file.\n";

/// Every class and built-in type in the Godot version the addon is tested with.
/// `scripts/engines/check-godot-host.sh` compares it with that Godot.
const GODOT_TYPES: &str = include_str!("godot_types.txt");

/// Names a script variable can't have: GDScript's keywords and small types, and what every
/// `RefCounted` already declares that a variable may not hide.
pub(crate) const RESERVED_FIELDS: &str = "and as assert await bool break breakpoint class class_name const \
     continue elif else enum extends false float for func if in int is namespace not null or pass \
     preload property_list_changed return script script_changed self signal static super trait true \
     var void while yield";

const GDSCRIPT_BOOL: &str = "bool";
const GDSCRIPT_FLOAT: &str = "float";
const GDSCRIPT_INT: &str = "int";
const SPEAKERS_CLASS: &str = "Speakers";

/// The script at `path`, whose file name gives its class name.
pub(crate) fn godot(schema: &ProjectSchema, path: &str) -> Result<String, BindingsError> {
    let mut types = Scope::reserving(
        Language::GdScript,
        GODOT_TYPES.lines(),
        "one of Godot's own types",
    );
    let stem = Path::new(path).file_stem().unwrap_or_default();
    let file = Item::Other(format!("the file `{path}`"));
    let class_name = types.claim(pascal_case(&stem.to_string_lossy()), file)?;
    types.claim(SPEAKERS_CLASS.to_owned(), "the list of speakers".into())?;

    let mut text = format!("{HEADER}class_name {class_name}\nextends RefCounted\n");
    let mut enums = BTreeMap::new();
    let mut names = String::new();
    for (name, SchemaTypeDefinition::Enum(definition)) in &schema.types {
        let source = Item::Type(name.clone());
        let code_name = definition.code_name.as_deref().unwrap_or(name);
        let type_name = types.claim(enum_name(code_name), source.clone())?;
        let names_constant = types.claim(constant_case(code_name) + "_NAMES", source)?;
        let mut scope = Scope::new(Language::GdScript);
        let _ = write!(text, "\nenum {type_name} {{\n");
        let _ = write!(names, "\nconst {names_constant} := {{\n");
        for value in &definition.values {
            let source = Item::Value {
                value: value.clone(),
                type_name: name.clone(),
            };
            let code_name = definition.value_code_names.get(value).unwrap_or(value);
            let member = scope.claim(constant_case(code_name), source)?;
            let _ = writeln!(text, "\t{member} = {},", stable_number(value));
            let _ = writeln!(names, "\t{type_name}.{member}: {},", quoted(value));
        }
        text.push_str("}\n");
        names.push_str("}\n");
        let definition = Enum {
            type_name,
            names_constant,
        };
        enums.insert(name.as_str(), definition);
    }
    text += &names;

    if !schema.speakers.is_empty() {
        text += &speakers(schema)?;
    }
    for (name, effect) in &schema.effects {
        let source = Item::Effect(name.clone());
        let type_name = types.claim(effect_type(name, effect), source.clone())?;
        let fields = fields(&source, &effect.params, &enums)?;
        let constants = format!("\tconst EFFECT := {}\n", quoted(name));
        text += &call(&type_name, &constants, &fields);
    }
    for (name, condition) in &schema.conditions {
        let source = Item::Condition(name.clone());
        let type_name = types.claim(condition_type(name, condition), source.clone())?;
        let fields = fields(&source, &condition.params, &enums)?;
        let returns = match &condition.returns {
            ConditionReturnType::Bool => "TYPE_BOOL",
            ConditionReturnType::Enum(returned) => &enums[returned.as_str()].names_constant,
        };
        let constants = format!(
            "\tconst CONDITION := {}\n\tconst RETURNS := {returns}\n",
            quoted(name)
        );
        text += &call(&type_name, &constants, &fields);
    }
    Ok(text)
}

struct Enum {
    type_name: String,
    /// The constant that maps its values to the names dialogue uses.
    names_constant: String,
}

struct Field<'a> {
    name: String,
    type_name: &'a str,
    /// How the addon checks the argument: a Godot type, or an enum's names.
    accepts: &'a str,
}

fn fields<'a>(
    owner: &Item,
    parameters: &[ParameterDefinition],
    enums: &'a BTreeMap<&str, Enum>,
) -> Result<Vec<Field<'a>>, BindingsError> {
    let mut scope = Scope::reserving(
        Language::GdScript,
        RESERVED_FIELDS.split_whitespace(),
        "a word GDScript reserves",
    );
    let mut fields = Vec::new();
    for parameter in parameters {
        let source = Item::Other(format!("parameter `{}` of {owner}", parameter.name));
        let (type_name, accepts) = match &parameter.type_ref {
            SchemaTypeRef::String
            | SchemaTypeRef::Symbol
            | SchemaTypeRef::Speaker
            | SchemaTypeRef::Registry(_) => ("String", "TYPE_STRING"),
            SchemaTypeRef::Int => (GDSCRIPT_INT, "TYPE_INT"),
            SchemaTypeRef::Float => (GDSCRIPT_FLOAT, "TYPE_FLOAT"),
            SchemaTypeRef::Bool => (GDSCRIPT_BOOL, "TYPE_BOOL"),
            SchemaTypeRef::Enum(name) => {
                let definition = &enums[name.as_str()];
                (
                    definition.type_name.as_str(),
                    definition.names_constant.as_str(),
                )
            }
            SchemaTypeRef::Array(_) => return Err(BindingsError::Array { item: source }),
        };
        fields.push(Field {
            name: scope.claim(
                snake_case(parameter.code_name.as_deref().unwrap_or(&parameter.name)),
                source,
            )?,
            type_name,
            accepts,
        });
    }
    Ok(fields)
}

/// A class for one effect or condition.
fn call(type_name: &str, constants: &str, fields: &[Field<'_>]) -> String {
    let mut text = format!("\n\nclass {type_name}:\n\textends RefCounted\n{constants}");
    if fields.is_empty() {
        return text + "\tconst PARAMETERS := {}\n";
    }
    text.push_str("\tconst PARAMETERS := {\n");
    for field in fields {
        let _ = writeln!(text, "\t\t{}: {},", quoted(&field.name), field.accepts);
    }
    text.push_str("\t}\n");
    for field in fields {
        let _ = writeln!(text, "\tvar {}: {}", field.name, field.type_name);
    }
    text
}

fn speakers(schema: &ProjectSchema) -> Result<String, BindingsError> {
    let mut scope = Scope::new(Language::GdScript);
    let mut text = format!("\n\nclass {SPEAKERS_CLASS}:\n\textends RefCounted\n");
    for (speaker, definition) in &schema.speakers {
        let name = scope.claim(
            constant_case(definition.code_name.as_deref().unwrap_or(speaker)),
            Item::Speaker(speaker.clone()),
        )?;
        let _ = writeln!(text, "\tconst {name} := {}", quoted(speaker));
    }
    Ok(text)
}

/// A variable can't have the name of an enum, and only a capital tells most of them apart.
pub(crate) fn enum_name(name: &str) -> String {
    let mut cased = pascal_case(name);
    if cased == snake_case(name) {
        cased.push_str("Type");
    }
    cased
}
