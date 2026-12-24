//! Help for a name that looks like a known one and isn't it.

use super::super::arguments::{Suggestion, SuggestionCharacter, SuggestionCharacterExpected};

diagnostic_contracts! {
    primary {}
    auxiliary {
        DIFFERENT_CHARACTER: SuggestionCharacterExpected =
            "diagnostic-lookalike-character-help-suggestion";
        EXTRA_CHARACTER: SuggestionCharacter = "diagnostic-lookalike-extra-help-suggestion";
        MISSING_CHARACTER: SuggestionCharacter = "diagnostic-lookalike-missing-help-suggestion";
        STORED_DIFFERENTLY: Suggestion = "diagnostic-lookalike-stored-help-suggestion";
    }
}
