use super::arguments::Detail;

diagnostic_contracts! {
    primary {
        INVALID: Detail = ("RECITE_IMPORT001", "diagnostic-import-001");
        UNSUPPORTED: Detail = ("RECITE_IMPORT002", "diagnostic-import-002");
        LOSS: Detail = ("RECITE_IMPORT003", "diagnostic-import-003");
    }
}
