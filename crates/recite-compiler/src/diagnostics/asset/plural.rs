use recite_core::ast::InterpolationType;
use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::asset as asset_contracts;
use recite_core::{Diagnostic, SourceSpan};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PluralError {
    Newline,
    /// A `bind=` plural line binds no `count`.
    MissingCount,
    /// A `bind=` plural line binds `count` as something other than an int.
    CountType,
    /// A plural line that reads inputs has no `plural=`.
    MissingInput,
    /// `plural=` on a line without a `|` form.
    SingleForm,
    /// The schema declares the plural input as something other than an int.
    InputType {
        input: String,
        value_type: InterpolationType,
    },
    /// A `{count}` placeholder on a plural line whose `plural=` names another input.
    CountPlaceholder {
        input: String,
    },
}

pub(crate) fn invalid_plural_line(span: SourceSpan, error: PluralError) -> Diagnostic {
    match error {
        PluralError::Newline => asset_contracts::INVALID_PLURAL_NEWLINE.error(
            "invalid plural line: plural lines must contain exactly one singular and one plural body line",
            span,
            (),
        ),
        PluralError::MissingCount => asset_contracts::INVALID_PLURAL_MISSING_COUNT.error(
            "invalid plural line: a line with `bind=` binds its count with `bind=(count:int=$value)`",
            span,
            (),
        ),
        PluralError::CountType => asset_contracts::INVALID_PLURAL_COUNT_TYPE.error(
            "invalid plural line: the `count` binding must have type `int`",
            span,
            (),
        ),
        PluralError::MissingInput => asset_contracts::INVALID_PLURAL_MISSING_INPUT.error(
            "invalid plural line: name the int input that picks the form with `plural=`",
            span,
            (),
        ),
        PluralError::SingleForm => asset_contracts::PLURAL_INPUT_ON_SINGLE_FORM.error(
            "`plural=` picks between two forms, and this line has no `|` form",
            span,
            (),
        ),
        PluralError::InputType { input, value_type } => {
            let type_ref = value_type.spelling().to_owned();
            asset_contracts::INVALID_PLURAL_INPUT_TYPE.error(
                format!(
                    "invalid plural line: plural input `{input}` is a {type_ref}; it must be an int"
                ),
                span,
                arguments::InputTypeRef { input, type_ref },
            )
        }
        PluralError::CountPlaceholder { input } => asset_contracts::PLURAL_COUNT_PLACEHOLDER.error(
            format!(
                "invalid plural line: `{{count}}` here would read the plural input; write `{{{input}}}`"
            ),
            span,
            arguments::Name { name: input },
        ),
    }
}
