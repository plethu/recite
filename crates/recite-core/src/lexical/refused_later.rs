use super::{NameProblem, check_name, is_symbol, visible_character};
use crate::diagnostic_contracts::{arguments, compiler::names as contracts};
use crate::{Diagnostic, DiagnosticSeverity, SourceSpan};

/// Warns about a block, speaker, metadata key or enum value that compiles and that
/// [`check_name`] refuses. Recite 0.4.0 uses that rule for every name. `span` is read only for a
/// name that gets the warning.
#[must_use]
pub fn name_refused_later(name: &str, span: impl FnOnce() -> SourceSpan) -> Option<Diagnostic> {
    if is_symbol(name) {
        return None;
    }
    let character = match check_name(name).err()? {
        NameProblem::Character { character, .. } | NameProblem::FullWidth { character, .. } => {
            visible_character(character)
        }
        NameProblem::NotNormalized { .. } => {
            return Some(
                contracts::REFUSED_LATER_NOT_NORMALIZED
                    .diagnostic(
                        DiagnosticSeverity::Warning,
                        format!("Recite 0.4.0 won't accept the name `{name}`, because it is stored in an unusual form"),
                        span(),
                        arguments::Name {
                            name: name.to_owned(),
                        },
                    )
                    .with_help_presentation(
                        contracts::REFUSED_LATER_NOT_NORMALIZED_HELP.presentation(()),
                    ),
            );
        }
        NameProblem::Empty => return None,
    };
    Some(
        contracts::REFUSED_LATER
            .diagnostic(
                DiagnosticSeverity::Warning,
                format!(
                    "Recite 0.4.0 won't accept the name `{name}`, because of the '{character}'"
                ),
                span(),
                arguments::NameCharacter {
                    name: name.to_owned(),
                    character,
                },
            )
            .with_help_presentation(contracts::REFUSED_LATER_HELP.presentation(())),
    )
}
