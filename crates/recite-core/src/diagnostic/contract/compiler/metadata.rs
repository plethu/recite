use super::super::arguments::{
    Key, KeyDomainSelector, KeyDomainValue, KeyExpectedActual, KeyExpectedValue, KeySelector,
    KeyTarget,
};

diagnostic_contracts! {
    primary(explained) {
        UNKNOWN_KEY: Key = ("RECITE_VALIDATE026", "diagnostic-validate-026");
        INVALID_TARGET: KeyTarget = ("RECITE_VALIDATE027", "diagnostic-validate-027");
        DUPLICATE_KEY: Key = ("RECITE_VALIDATE028", "diagnostic-validate-028");
        WRONG_VALUE_TYPE: KeyExpectedActual = ("RECITE_VALIDATE029", "diagnostic-validate-029");
        INVALID_VALUE: KeyExpectedValue = ("RECITE_VALIDATE030", "diagnostic-validate-030");
        INVALID_DOMAIN_VALUE: KeyDomainValue = ("RECITE_VALIDATE031", "diagnostic-validate-031");
        MISSING_DOMAIN_CONTEXT: KeyDomainSelector =
            ("RECITE_VALIDATE032", "diagnostic-validate-032");
        MALFORMED_DOMAIN_CONTEXT: KeySelector = ("RECITE_VALIDATE033", "diagnostic-validate-033");
    }
    auxiliary {
        UNKNOWN_KEY_HELP: () = "diagnostic-validate-026-help";
        INVALID_TARGET_HELP: () = "diagnostic-validate-027-help";
        DUPLICATE_KEY_HELP: () = "diagnostic-validate-028-help";
        WRONG_VALUE_TYPE_HELP: () = "diagnostic-validate-029-help";
        INVALID_VALUE_HELP: () = "diagnostic-validate-030-help";
        INVALID_DOMAIN_VALUE_HELP: () = "diagnostic-validate-031-help";
        MISSING_DOMAIN_CONTEXT_HELP: () = "diagnostic-validate-032-help";
        MALFORMED_DOMAIN_CONTEXT_HELP: () = "diagnostic-validate-033-help";
    }
}
