//! Checks one call argument against its schema signature. Conditions and
//! effects share this policy and differ only in the diagnostics they report.
use recite_core::{
    ScalarValue,
    ast::Argument,
    schema::{ProjectSchema, SchemaTypeDefinition, SchemaTypeRef},
};

/// Why an argument does not satisfy its parameter type.
pub(super) enum ArgumentMismatch<'a> {
    /// The argument's shape cannot carry the parameter type; holds the
    /// argument's displayed type.
    WrongType(&'static str),
    /// The argument names a value the referenced schema set does not declare.
    UnknownValue(&'a str),
}

pub(super) fn check_argument<'a>(
    schema: &ProjectSchema,
    argument: &'a Argument,
    type_ref: &SchemaTypeRef,
) -> Result<(), ArgumentMismatch<'a>> {
    let wrong_type = || ArgumentMismatch::WrongType(display_argument_type(argument));
    let known = |known: bool, value: &'a str| {
        if known {
            Ok(())
        } else {
            Err(ArgumentMismatch::UnknownValue(value))
        }
    };
    let valid_shape = match type_ref {
        SchemaTypeRef::String => matches!(argument, Argument::Value(ScalarValue::String(_))),
        SchemaTypeRef::Symbol => matches!(argument, Argument::Identifier(_)),
        SchemaTypeRef::Int => matches!(argument, Argument::Value(ScalarValue::Integer(_))),
        SchemaTypeRef::Float => matches!(argument, Argument::Value(ScalarValue::Float(_))),
        SchemaTypeRef::Bool => matches!(argument, Argument::Value(ScalarValue::Boolean(_))),
        SchemaTypeRef::Speaker => {
            let value = argument_reference_value(argument).ok_or_else(wrong_type)?;
            return known(schema.speakers.contains_key(value), value);
        }
        SchemaTypeRef::Enum(enum_name) => {
            let value = argument_reference_value(argument).ok_or_else(wrong_type)?;
            let SchemaTypeDefinition::Enum(definition) =
                schema.types.get(enum_name).ok_or_else(wrong_type)?;
            return known(definition.values.contains(value), value);
        }
        SchemaTypeRef::Registry(registry_name) => {
            let value = argument_reference_value(argument).ok_or_else(wrong_type)?;
            let registry = schema
                .registries
                .get(registry_name)
                .ok_or_else(wrong_type)?;
            return known(registry.values.contains(value), value);
        }
        SchemaTypeRef::Array(_) => false,
    };
    if valid_shape {
        Ok(())
    } else {
        Err(wrong_type())
    }
}

fn argument_reference_value(argument: &Argument) -> Option<&str> {
    match argument {
        Argument::Identifier(value) => Some(value.as_str()),
        Argument::Value(ScalarValue::String(value)) => Some(value.as_str()),
        Argument::Value(_) => None,
    }
}

fn display_argument_type(argument: &Argument) -> &'static str {
    match argument {
        Argument::Identifier(_) => "identifier",
        Argument::Value(ScalarValue::String(_)) => "string",
        Argument::Value(ScalarValue::Integer(_)) => "int",
        Argument::Value(ScalarValue::Float(_)) => "float",
        Argument::Value(ScalarValue::Boolean(_)) => "bool",
    }
}
