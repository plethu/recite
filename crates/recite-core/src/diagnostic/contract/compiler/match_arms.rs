use super::super::arguments::{EnumMissing, Pattern, PatternEnum, Suggestion};

diagnostic_contracts! {
    primary(explained) {
        DUPLICATE_CASE: Pattern = ("RECITE_VALIDATE052", "diagnostic-validate-052");
        CASE_AFTER_WILDCARD: Pattern = ("RECITE_VALIDATE053", "diagnostic-validate-053");
        UNKNOWN_VARIANT: PatternEnum = ("RECITE_VALIDATE054", "diagnostic-validate-054");
        NON_EXHAUSTIVE: EnumMissing = ("RECITE_VALIDATE055", "diagnostic-validate-055");
    }
    auxiliary {
        DUPLICATE_CASE_RELATED: () = "diagnostic-validate-052-related";
        DUPLICATE_CASE_HELP: () = "diagnostic-validate-052-help";
        CASE_AFTER_WILDCARD_RELATED: () = "diagnostic-validate-053-related";
        CASE_AFTER_WILDCARD_HELP: () = "diagnostic-validate-053-help";
        UNKNOWN_VARIANT_HELP: () = "diagnostic-validate-054-help";
        UNKNOWN_VARIANT_SUGGESTION: Suggestion = "diagnostic-validate-054-help-suggestion";
        NON_EXHAUSTIVE_HELP: () = "diagnostic-validate-055-help";
    }
}
