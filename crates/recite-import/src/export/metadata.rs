//! Metadata values as text.
use recite_core::ast::{SourceMetadataScalar, SourceMetadataValue};

pub(super) fn scalars(value: &SourceMetadataValue) -> impl Iterator<Item = &SourceMetadataScalar> {
    match value {
        SourceMetadataValue::Scalar(scalar) => std::slice::from_ref(scalar),
        SourceMetadataValue::Array(scalars) => scalars.as_slice(),
    }
    .iter()
}

pub(super) fn scalar_text(scalar: &SourceMetadataScalar) -> String {
    match scalar {
        SourceMetadataScalar::Symbol(text) | SourceMetadataScalar::StringLiteral(text) => {
            text.clone()
        }
        SourceMetadataScalar::Integer(number) => number.to_string(),
        SourceMetadataScalar::Float(number) => number.to_string(),
        SourceMetadataScalar::Bool(value) => value.to_string(),
    }
}
