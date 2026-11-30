use recite_core::{Diagnostic, SourceSpan};

use recite_core::diagnostic_contracts::compiler::asset as asset_contracts;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PluralError {
    Newline,
    MissingCount,
    CountType,
}

pub(crate) fn invalid_plural_line(span: SourceSpan, error: PluralError) -> Diagnostic {
    let (contract, message) = match error {
        PluralError::Newline => (
            &asset_contracts::INVALID_PLURAL_NEWLINE,
            "invalid plural line: plural lines must contain exactly one singular and one plural body line",
        ),
        PluralError::MissingCount => (
            &asset_contracts::INVALID_PLURAL_MISSING_COUNT,
            "invalid plural line: plural lines require `bind=(count:int=$value)`",
        ),
        PluralError::CountType => (
            &asset_contracts::INVALID_PLURAL_COUNT_TYPE,
            "invalid plural line: the `count` binding must have type `int`",
        ),
    };
    contract.error(message, span, ())
}
