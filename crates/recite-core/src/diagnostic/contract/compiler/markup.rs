use super::super::arguments::{ParentChild, Tag, TagExpectedTag};

diagnostic_contracts! {
    primary(explained) {
        UNKNOWN_TAG: Tag = ("RECITE_VALIDATE022", "diagnostic-validate-022");
        UNBALANCED_BRACKET: () = ("RECITE_VALIDATE023", "diagnostic-validate-023-bracket");
        UNBALANCED_STANDALONE: Tag = ("RECITE_VALIDATE023", "diagnostic-validate-023-standalone");
        UNBALANCED_NO_OPENING: Tag = ("RECITE_VALIDATE023", "diagnostic-validate-023-no-opening");
        UNBALANCED_MISMATCH: TagExpectedTag =
            ("RECITE_VALIDATE023", "diagnostic-validate-023-mismatch");
        MISSING_CLOSING: Tag = ("RECITE_VALIDATE024", "diagnostic-validate-024");
        INVALID_NESTING: ParentChild = ("RECITE_VALIDATE025", "diagnostic-validate-025");
        UNDECLARED_PAIR: Tag = ("RECITE_VALIDATE062", "diagnostic-validate-062");
    }
    auxiliary {
        UNKNOWN_TAG_HELP: () = "diagnostic-validate-022-help";
        UNBALANCED_HELP: () = "diagnostic-validate-023-help";
        UNBALANCED_RELATED: () = "diagnostic-validate-023-related";
        MISSING_CLOSING_HELP: Tag = "diagnostic-validate-024-help";
        INVALID_NESTING_RELATED: () = "diagnostic-validate-025-related";
        INVALID_NESTING_HELP: ParentChild = "diagnostic-validate-025-help";
        UNDECLARED_PAIR_HELP: Tag = "diagnostic-validate-062-help";
    }
}
