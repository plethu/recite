use super::super::arguments::{BlockId, Path, Reference, Speaker, Suggestion};

diagnostic_contracts! {
    primary(explained) {
        MISSING_DEFAULT: () = ("RECITE_VALIDATE005", "diagnostic-validate-005");
        AMBIGUOUS_DEFAULT: BlockId = ("RECITE_VALIDATE006", "diagnostic-validate-006");
        UNKNOWN_REFERENCE: Reference = ("RECITE_VALIDATE007", "diagnostic-validate-007");
        DUPLICATE_BLOCK: BlockId = ("RECITE_VALIDATE009", "diagnostic-validate-009");
        DUPLICATE_PATH: Path = ("RECITE_VALIDATE010", "diagnostic-validate-010");
        AMBIGUOUS_COMPILED_BLOCK: BlockId = ("RECITE_VALIDATE011", "diagnostic-validate-011");
        UNKNOWN_SPEAKER: Speaker = ("RECITE_VALIDATE051", "diagnostic-validate-051");
    }
    auxiliary {
        MISSING_DEFAULT_HELP: () = "diagnostic-validate-005-help";
        UNKNOWN_REFERENCE_SUGGESTION: Suggestion = "diagnostic-validate-007-help-suggestion";
        UNKNOWN_SPEAKER_HELP: () = "diagnostic-validate-051-help";
        UNKNOWN_SPEAKER_SUGGESTION: Suggestion = "diagnostic-validate-051-help-suggestion";
        AMBIGUOUS_DEFAULT_RELATED: () = "diagnostic-validate-006-related";
        AMBIGUOUS_DEFAULT_HELP: () = "diagnostic-validate-006-help";
        DUPLICATE_BLOCK_RELATED: () = "diagnostic-validate-009-related";
        DUPLICATE_BLOCK_HELP: () = "diagnostic-validate-009-help";
        DUPLICATE_PATH_RELATED: () = "diagnostic-validate-010-related";
        DUPLICATE_PATH_HELP: () = "diagnostic-validate-010-help";
        AMBIGUOUS_COMPILED_RELATED: () = "diagnostic-validate-011-related";
        AMBIGUOUS_COMPILED_HELP: () = "diagnostic-validate-011-help";
    }
}
