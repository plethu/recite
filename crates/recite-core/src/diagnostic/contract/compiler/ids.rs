use super::super::arguments::Id;

diagnostic_contracts! {
    primary(explained) {
        MISSING_LINE: () = ("RECITE_ID001", "diagnostic-id-001");
        MISSING_CHOICE: () = ("RECITE_ID002", "diagnostic-id-002");
        DUPLICATE_LINE: Id = ("RECITE_ID003", "diagnostic-id-003");
        DUPLICATE_CHOICE: Id = ("RECITE_ID004", "diagnostic-id-004");
        MALFORMED_LINE: Id = ("RECITE_ID007", "diagnostic-id-007");
        MALFORMED_CHOICE: Id = ("RECITE_ID008", "diagnostic-id-008");
    }
    auxiliary {
        MISSING_LINE_HELP: () = "diagnostic-id-001-help";
        MISSING_CHOICE_HELP: () = "diagnostic-id-002-help";
        DUPLICATE_LINE_RELATED: () = "diagnostic-id-003-related";
        DUPLICATE_LINE_HELP: () = "diagnostic-id-003-help";
        DUPLICATE_CHOICE_RELATED: () = "diagnostic-id-004-related";
        DUPLICATE_CHOICE_HELP: () = "diagnostic-id-004-help";
        MALFORMED_LINE_HELP: () = "diagnostic-id-007-help";
        MALFORMED_CHOICE_HELP: () = "diagnostic-id-008-help";
    }
}
