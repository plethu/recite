use super::super::arguments::{
    ChoiceIdStatementKind, InputTypeRef, Key, LineId, LineIdStatementKind, Name, Owner, Suggestion,
};

diagnostic_contracts! {
    primary(explained) {
        INVALID_SOURCE_SPAN_FILE: Owner = ("RECITE_VALIDATE008", "diagnostic-validate-008-file");
        INVALID_SOURCE_SPAN_ORDER: Owner = ("RECITE_VALIDATE008", "diagnostic-validate-008-order");
        MISSING_CHOICE_TARGET: () = ("RECITE_VALIDATE012", "diagnostic-validate-012");
        UNSUPPORTED_LINE_CHILD: LineIdStatementKind =
            ("RECITE_VALIDATE013", "diagnostic-validate-013");
        UNSUPPORTED_CHOICE_CHILD: ChoiceIdStatementKind =
            ("RECITE_VALIDATE014", "diagnostic-validate-014");
        UNKNOWN_CHOICE_ECHO: LineId = ("RECITE_VALIDATE015", "diagnostic-validate-015");
        NON_FINITE_FLOAT: () = ("RECITE_VALIDATE016", "diagnostic-validate-016-condition");
        NON_FINITE_EFFECT_FLOAT: () = ("RECITE_VALIDATE016", "diagnostic-validate-016-effect");
        NON_FINITE_METADATA_FLOAT: Key = ("RECITE_VALIDATE016", "diagnostic-validate-016-metadata");
        INVALID_INTERPOLATION_SYNTAX: () =
            ("RECITE_VALIDATE045", "diagnostic-validate-045-unterminated");
        INVALID_INTERPOLATION_UNESCAPED: () =
            ("RECITE_VALIDATE045", "diagnostic-validate-045-unescaped");
        INVALID_INTERPOLATION_NAME: Key =
            ("RECITE_VALIDATE045", "diagnostic-validate-045-invalid-name");
        INVALID_INTERPOLATION_DUPLICATE: Key =
            ("RECITE_VALIDATE045", "diagnostic-validate-045-duplicate");
        INVALID_INTERPOLATION_UNUSED: Key =
            ("RECITE_VALIDATE045", "diagnostic-validate-045-unused");
        INVALID_INTERPOLATION_UNBOUND: Key =
            ("RECITE_VALIDATE045", "diagnostic-validate-045-unbound");
        UNDECLARED_INPUT: Name = ("RECITE_VALIDATE045", "diagnostic-validate-045-undeclared-input");
        INVALID_PLURAL_NEWLINE: () = ("RECITE_VALIDATE046", "diagnostic-validate-046-newline");
        INVALID_PLURAL_MISSING_COUNT: () =
            ("RECITE_VALIDATE046", "diagnostic-validate-046-missing-count");
        INVALID_PLURAL_COUNT_TYPE: () =
            ("RECITE_VALIDATE046", "diagnostic-validate-046-count-type");
        INVALID_PLURAL_MISSING_INPUT: () =
            ("RECITE_VALIDATE046", "diagnostic-validate-046-missing-input");
        PLURAL_INPUT_ON_SINGLE_FORM: () =
            ("RECITE_VALIDATE046", "diagnostic-validate-046-single-form");
        INVALID_PLURAL_INPUT_TYPE: InputTypeRef =
            ("RECITE_VALIDATE046", "diagnostic-validate-046-input-type");
        PLURAL_COUNT_PLACEHOLDER: Name =
            ("RECITE_VALIDATE046", "diagnostic-validate-046-count-placeholder");
    }
    auxiliary {
        MISSING_CHOICE_TARGET_HELP: () = "diagnostic-validate-012-help";
        UNSUPPORTED_LINE_CHILD_RELATED: () = "diagnostic-validate-013-related";
        UNSUPPORTED_LINE_CHILD_HELP: () = "diagnostic-validate-013-help";
        UNSUPPORTED_CHOICE_CHILD_RELATED: () = "diagnostic-validate-014-related";
        UNSUPPORTED_CHOICE_CHILD_HELP: () = "diagnostic-validate-014-help";
        UNKNOWN_CHOICE_ECHO_HELP: () = "diagnostic-validate-015-help";
        NON_FINITE_FLOAT_HELP: () = "diagnostic-validate-016-help";
        INTERPOLATION_NAME_SUGGESTION: Suggestion =
            "diagnostic-validate-045-invalid-name-help-suggestion";
        INTERPOLATION_NAME_LOOKS_THE_SAME: Suggestion =
            "diagnostic-validate-045-invalid-name-looks-the-same-help-suggestion";
    }
}
