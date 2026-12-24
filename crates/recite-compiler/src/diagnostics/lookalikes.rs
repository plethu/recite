use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::lookalikes as contracts;
use recite_core::{Diagnostic, DiagnosticAuxiliaryContract, DiagnosticPresentation};
use unicode_normalization::UnicodeNormalization;

use crate::validation::{Lookalikes, NameSuggestion};

/// Offers the known name `written` looks like, when there is one. The diagnostic's span has to
/// cover only `written`, because that is what the suggestion's fix replaces.
pub(crate) fn or_lookalike<'c>(
    diagnostic: Diagnostic,
    written: &str,
    known: impl IntoIterator<Item = &'c str> + Clone,
) -> Diagnostic {
    match Lookalikes::new(known.clone()).find(written, known) {
        Some(meant) => {
            diagnostic.with_help_presentation(lookalike_help(written, meant, meant.to_owned()))
        }
        None => diagnostic,
    }
}

/// Help offering `replacement`, which is the suggested name as it would be written there.
pub(crate) fn suggestion_help(
    written: &str,
    suggestion: NameSuggestion<'_>,
    similar: &'static DiagnosticAuxiliaryContract<arguments::Suggestion>,
    replacement: impl FnOnce(&str) -> String,
) -> DiagnosticPresentation {
    match suggestion {
        NameSuggestion::Similar(name) => similar.presentation(arguments::Suggestion {
            suggestion: replacement(name),
        }),
        NameSuggestion::LooksTheSame(name) => lookalike_help(written, name, replacement(name)),
    }
}

/// Says which character differs, since a reader can't see it.
fn lookalike_help(written: &str, meant: &str, suggestion: String) -> DiagnosticPresentation {
    if written.nfc().eq(meant.nfc()) {
        return contracts::STORED_DIFFERENTLY.presentation(arguments::Suggestion { suggestion });
    }
    match first_difference(written, meant) {
        (Some(character), Some(expected)) => {
            contracts::DIFFERENT_CHARACTER.presentation(arguments::SuggestionCharacterExpected {
                suggestion,
                character: with_code_point(character),
                expected: with_code_point(expected),
            })
        }
        (Some(extra), None) => {
            contracts::EXTRA_CHARACTER.presentation(arguments::SuggestionCharacter {
                suggestion,
                character: code_point(extra),
            })
        }
        (None, Some(missing)) => {
            contracts::MISSING_CHARACTER.presentation(arguments::SuggestionCharacter {
                suggestion,
                character: code_point(missing),
            })
        }
        (None, None) => {
            contracts::STORED_DIFFERENTLY.presentation(arguments::Suggestion { suggestion })
        }
    }
}

/// The first character of each name between what they share at the start and at the end.
fn first_difference(written: &str, meant: &str) -> (Option<char>, Option<char>) {
    let shared = |left: &[char], right: &[char]| {
        let pairs = left.iter().zip(right);
        pairs.take_while(|(left, right)| left == right).count()
    };
    let mut written = written.chars().collect::<Vec<_>>();
    let mut meant = meant.chars().collect::<Vec<_>>();
    let start = shared(&written, &meant);
    written.drain(..start);
    meant.drain(..start);
    written.reverse();
    meant.reverse();
    let end = shared(&written, &meant);
    let first = |rest: &[char]| rest[end..].last().copied();
    (first(&written), first(&meant))
}

fn with_code_point(character: char) -> String {
    format!("`{character}` ({})", code_point(character))
}

fn code_point(character: char) -> String {
    format!("U+{:04X}", u32::from(character))
}
