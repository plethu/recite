use super::super::arguments::{
    Function, FunctionArgumentExpectedActual, FunctionArgumentExpectedValue,
    FunctionExpectedActual, FunctionMode,
};

diagnostic_contracts! {
    primary(explained) {
        UNKNOWN_FUNCTION: Function = ("RECITE_VALIDATE017", "diagnostic-validate-017");
        WRONG_ARITY: FunctionExpectedActual = ("RECITE_VALIDATE018", "diagnostic-validate-018");
        WRONG_ARGUMENT_TYPE: FunctionArgumentExpectedActual =
            ("RECITE_VALIDATE019", "diagnostic-validate-019");
        UNSUPPORTED_MODE: FunctionMode = ("RECITE_VALIDATE020", "diagnostic-validate-020");
        INVALID_ARGUMENT_VALUE: FunctionArgumentExpectedValue =
            ("RECITE_VALIDATE021", "diagnostic-validate-021");
    }
    auxiliary {
        UNKNOWN_FUNCTION_HELP: () = "diagnostic-validate-017-help";
        WRONG_ARITY_HELP: () = "diagnostic-validate-018-help";
        UNSUPPORTED_MODE_HELP: () = "diagnostic-validate-020-help";
        INVALID_ARGUMENT_VALUE_HELP: () = "diagnostic-validate-021-help";
    }
}
