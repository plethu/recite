//! Names in code for what a language can't call by its own name.
use std::collections::BTreeMap;

use recite_core::schema::{ProjectSchema, SchemaTypeDefinition};

use super::Game;
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::item::Item;
use crate::schema_bindings::names::snake_case;

/// Gives a `code_name` to everything in `schema` that `game` has no name for, or whose name is
/// taken.
pub(in crate::migration) fn add_code_names(
    game: Game,
    schema: &mut ProjectSchema,
) -> Result<(), BindingsError> {
    let mut renamed = BTreeMap::<Item, CodeName>::new();
    loop {
        let Err(error) = game.types(schema) else {
            return Ok(());
        };
        let (item, name) = match &error {
            BindingsError::Clash { second, .. } => {
                let name = renamed.get(second).map(CodeName::next);
                (second, name.or_else(|| CodeName::second(second)))
            }
            BindingsError::NoName { item } | BindingsError::Letter { item, .. } => {
                (item, CodeName::kind(item))
            }
            _ => return Err(error),
        };
        let Some(name) = name else {
            return Err(error);
        };
        rename(schema, item, name.to_string());
        renamed.insert(item.clone(), name);
    }
}

struct CodeName {
    word: String,
    number: usize,
}

impl CodeName {
    /// `item`'s own name with a number, because something else has it already.
    fn second(item: &Item) -> Option<Self> {
        let name = match item {
            Item::Type(name)
            | Item::Value { value: name, .. }
            | Item::Speaker(name)
            | Item::Effect(name)
            | Item::Condition(name) => name,
            Item::Other(_) => return None,
        };
        Some(Self {
            word: snake_case(name),
            number: 2,
        })
    }

    /// What `item` is, because its own name can't be written in code.
    fn kind(item: &Item) -> Option<Self> {
        let word = match item {
            Item::Type(_) => "type",
            Item::Value { .. } => "value",
            Item::Speaker(_) => "speaker",
            Item::Effect(_) => "effect",
            Item::Condition(_) => "condition",
            Item::Other(_) => return None,
        };
        Some(Self {
            word: word.to_owned(),
            number: 1,
        })
    }

    fn next(&self) -> Self {
        Self {
            word: self.word.clone(),
            number: self.number + 1,
        }
    }
}

impl std::fmt::Display for CodeName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.number {
            1 => formatter.write_str(&self.word),
            number => write!(formatter, "{}_{number}", self.word),
        }
    }
}

fn rename(schema: &mut ProjectSchema, item: &Item, code_name: String) {
    let named = match item {
        Item::Type(name) => schema
            .types
            .get_mut(name)
            .map(|SchemaTypeDefinition::Enum(definition)| &mut definition.code_name),
        Item::Speaker(name) => schema
            .speakers
            .get_mut(name)
            .map(|named| &mut named.code_name),
        Item::Effect(name) => schema
            .effects
            .get_mut(name)
            .map(|named| &mut named.code_name),
        Item::Condition(name) => schema
            .conditions
            .get_mut(name)
            .map(|named| &mut named.code_name),
        Item::Value { value, type_name } => {
            if let Some(SchemaTypeDefinition::Enum(definition)) = schema.types.get_mut(type_name) {
                definition.value_code_names.insert(value.clone(), code_name);
            }
            return;
        }
        Item::Other(_) => None,
    };
    if let Some(named) = named {
        *named = Some(code_name);
    }
}
