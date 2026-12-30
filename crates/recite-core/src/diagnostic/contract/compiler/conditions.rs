use super::super::arguments::{
    Function, FunctionActual, FunctionArgumentExpectedActual, FunctionArgumentExpectedValue,
    FunctionExpectedActual, Limit, Reason,
};

diagnostic_contracts! {
    primary(explained) {
        UNKNOWN_FUNCTION: Function = ("RECITE_VALIDATE034", "diagnostic-validate-034");
        WRONG_ARITY: FunctionExpectedActual = ("RECITE_VALIDATE035", "diagnostic-validate-035");
        WRONG_ARGUMENT_TYPE: FunctionArgumentExpectedActual =
            ("RECITE_VALIDATE036", "diagnostic-validate-036");
        INVALID_ARGUMENT_VALUE: FunctionArgumentExpectedValue =
            ("RECITE_VALIDATE037", "diagnostic-validate-037");
        WRONG_RETURN_BOOL: FunctionActual = ("RECITE_VALIDATE038", "diagnostic-validate-038-bool");
        WRONG_RETURN_ENUM: FunctionActual = ("RECITE_VALIDATE038", "diagnostic-validate-038-enum");
        UNKNOWN_REASON: Reason = ("RECITE_VALIDATE039", "diagnostic-validate-039");
        PARAMETERIZED_REASON: Reason = ("RECITE_VALIDATE040", "diagnostic-validate-040");
        REASON_WITHOUT_REQUIREMENT: Reason = ("RECITE_VALIDATE041", "diagnostic-validate-041");
        UNSUPPORTED_CHOICE_VISIBILITY: () = ("RECITE_VALIDATE063", "diagnostic-validate-063");
        FALLBACK_CHOICE_AVAILABILITY: () = ("RECITE_VALIDATE064", "diagnostic-validate-064");
        ORPHAN_CHOICE_FALLBACK: () = ("RECITE_VALIDATE065", "diagnostic-validate-065");
        UNREACHABLE_CHOICE_FALLBACK: () = ("RECITE_VALIDATE066", "diagnostic-validate-066");
        DUPLICATE_CHOICE_FALLBACK: () = ("RECITE_VALIDATE067", "diagnostic-validate-067");
        MISSING_CHOICE_FALLBACK: () = ("RECITE_VALIDATE068", "diagnostic-validate-068");
        CONDITION_DEPTH_EXCEEDED: Limit = ("RECITE_VALIDATE050", "diagnostic-validate-050");
    }
    auxiliary {
        UNKNOWN_FUNCTION_HELP: () = "diagnostic-validate-034-help";
        WRONG_ARITY_HELP: () = "diagnostic-validate-035-help";
        INVALID_ARGUMENT_VALUE_HELP: () = "diagnostic-validate-037-help";
        UNKNOWN_REASON_HELP: () = "diagnostic-validate-039-help";
        PARAMETERIZED_REASON_HELP: () = "diagnostic-validate-040-help";
    }
}
