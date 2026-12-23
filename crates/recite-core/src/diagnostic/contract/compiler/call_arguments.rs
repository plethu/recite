//! Problems with the arguments of a condition or effect that both report the same way.

use super::super::arguments::{
    Function, FunctionName, FunctionNameParameters, FunctionTypeRef, Name,
};

diagnostic_contracts! {
    primary(explained) {
        UNKNOWN_NAME: FunctionNameParameters = ("RECITE_VALIDATE056", "diagnostic-validate-056");
        REPEATED: FunctionName = ("RECITE_VALIDATE057", "diagnostic-validate-057");
        MISSING: FunctionName = ("RECITE_VALIDATE058", "diagnostic-validate-058");
        NAMED_WITHOUT_SCHEMA: Function = ("RECITE_VALIDATE059", "diagnostic-validate-059");
        SAME_TYPE_BY_POSITION: FunctionTypeRef = ("RECITE_VALIDATE060", "diagnostic-validate-060");
    }
    auxiliary {
        NAMED_WITHOUT_SCHEMA_HELP: () = "diagnostic-validate-059-help";
        SAME_TYPE_BY_POSITION_HELP: Name = "diagnostic-validate-060-help";
    }
}
