//! The words Writer uses for a declared value's type, the same on the declarations sheet, in the
//! preview's value fields and in the rules editor.
use recite_core::ast::InterpolationType;
use recite_core::schema::SchemaTypeRef;

pub fn type_name(value: &SchemaTypeRef) -> String {
    match value {
        SchemaTypeRef::String => "Text".into(),
        SchemaTypeRef::Symbol => "Symbol".into(),
        SchemaTypeRef::Int => "Whole number".into(),
        SchemaTypeRef::Float => "Number".into(),
        SchemaTypeRef::Bool => "True or false".into(),
        SchemaTypeRef::Speaker => "Speaker".into(),
        SchemaTypeRef::Enum(name) | SchemaTypeRef::Registry(name) => name.clone(),
        SchemaTypeRef::Array(inner) => format!("List of {}", type_name(inner)),
    }
}

pub fn input_type_name(value: InterpolationType) -> String {
    type_name(&match value {
        InterpolationType::String => SchemaTypeRef::String,
        InterpolationType::Integer => SchemaTypeRef::Int,
        InterpolationType::Float => SchemaTypeRef::Float,
        InterpolationType::Boolean => SchemaTypeRef::Bool,
    })
}
