use recite_core::lexical::{PlaceholderSuggestion, suggest_placeholder_name};
use recite_core::{Diagnostic, SourceSpan};

use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::asset as asset_contracts;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InterpolationError {
    Unterminated,
    UnescapedClosingBrace,
    InvalidName(String),
    Duplicate(String),
    Unused(String),
    Unbound(String),
    /// A placeholder names an input the schema doesn't declare.
    UndeclaredInput(String),
}

pub(crate) fn invalid_interpolation(span: SourceSpan, error: InterpolationError) -> Diagnostic {
    match error {
        InterpolationError::Unterminated => asset_contracts::INVALID_INTERPOLATION_SYNTAX.error(
            "invalid interpolation binding: unterminated placeholder",
            span,
            (),
        ),
        InterpolationError::UnescapedClosingBrace => {
            asset_contracts::INVALID_INTERPOLATION_UNESCAPED.error(
                "invalid interpolation binding: unescaped closing brace",
                span,
                (),
            )
        }
        InterpolationError::InvalidName(name) => invalid_placeholder_name(span, name),
        InterpolationError::Duplicate(name) => asset_contracts::INVALID_INTERPOLATION_DUPLICATE
            .error(
                format!(
                    "invalid interpolation binding: placeholder `{name}` is declared more than once"
                ),
                span,
                arguments::Key { key: name },
            ),
        InterpolationError::Unused(name) => asset_contracts::INVALID_INTERPOLATION_UNUSED.error(
            format!("invalid interpolation binding: binding `{name}` is not used in the text"),
            span,
            arguments::Key { key: name },
        ),
        InterpolationError::Unbound(name) => asset_contracts::INVALID_INTERPOLATION_UNBOUND.error(
            format!("invalid interpolation binding: placeholder `{name}` has no binding"),
            span,
            arguments::Key { key: name },
        ),
        InterpolationError::UndeclaredInput(name) => asset_contracts::UNDECLARED_INPUT.error(
            format!("`{name}` is not an input the schema declares"),
            span,
            arguments::Name { name },
        ),
    }
}

/// `span` covers only the name, which is what the suggestion's fix replaces.
fn invalid_placeholder_name(span: SourceSpan, name: String) -> Diagnostic {
    let help = suggest_placeholder_name(&name).map(|suggestion| match suggestion {
        PlaceholderSuggestion::Respelled(suggestion) => {
            asset_contracts::INTERPOLATION_NAME_SUGGESTION
                .presentation(arguments::Suggestion { suggestion })
        }
        PlaceholderSuggestion::LooksTheSame(suggestion) => {
            asset_contracts::INTERPOLATION_NAME_LOOKS_THE_SAME
                .presentation(arguments::Suggestion { suggestion })
        }
    });
    let diagnostic = asset_contracts::INVALID_INTERPOLATION_NAME.error(
        format!("invalid interpolation binding: invalid placeholder name '{name}'"),
        span,
        arguments::Key { key: name },
    );
    match help {
        Some(help) => diagnostic.with_help_presentation(help),
        None => diagnostic,
    }
}
