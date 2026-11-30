use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use crate::{Diagnostic, SourceSpan};

pub(super) fn finite_f64_literal(
    diagnostics: &mut Vec<Diagnostic>,
    owner: &str,
    number: String,
    span: SourceSpan,
) -> Option<String> {
    if number.parse::<f64>().is_ok_and(f64::is_finite) {
        return Some(number);
    }

    diagnostics.push(manifest_contracts::FLOAT_NOT_REPRESENTABLE.error(
        format!("{owner} must be finite and representable as f64"),
        span,
        arguments::Owner {
            owner: owner.to_owned(),
        },
    ));
    None
}
