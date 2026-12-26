//! What a call takes, before a language says how to write it.
use recite_core::schema::{ParameterDefinition, SchemaTypeRef};

use super::BindingsError;
use super::item::Item;
use super::names::Scope;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldType<'schema> {
    Text,
    Int,
    Float,
    Bool,
    /// The schema's name for the type.
    Enum(&'schema str),
}

pub(crate) struct Field<'schema> {
    pub(crate) name: String,
    pub(crate) field_type: FieldType<'schema>,
}

/// A field for each of `owner`'s parameters. `scope` has the names they can't use.
pub(crate) fn fields<'schema>(
    mut scope: Scope,
    owner: &Item,
    parameters: &'schema [ParameterDefinition],
    cased: impl Fn(&str) -> String,
) -> Result<Vec<Field<'schema>>, BindingsError> {
    let mut fields = Vec::with_capacity(parameters.len());
    for parameter in parameters {
        let source = Item::Other(format!("parameter `{}` of {owner}", parameter.name));
        let field_type = match &parameter.type_ref {
            SchemaTypeRef::String
            | SchemaTypeRef::Symbol
            | SchemaTypeRef::Speaker
            | SchemaTypeRef::Registry(_) => FieldType::Text,
            SchemaTypeRef::Int => FieldType::Int,
            SchemaTypeRef::Float => FieldType::Float,
            SchemaTypeRef::Bool => FieldType::Bool,
            SchemaTypeRef::Enum(name) => FieldType::Enum(name),
            SchemaTypeRef::Array(_) => return Err(BindingsError::Array { item: source }),
        };
        let name = cased(parameter.code_name.as_deref().unwrap_or(&parameter.name));
        fields.push(Field {
            name: scope.claim(name, source)?,
            field_type,
        });
    }
    Ok(fields)
}
