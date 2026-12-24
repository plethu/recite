use super::arguments::{Character, Limit, Name, Reason, Suggestion};

diagnostic_contracts! {
    primary(explained) {
        PARSE001: () = ("RECITE_PARSE001", "diagnostic-parse-001");
        PARSE002: () = ("RECITE_PARSE002", "diagnostic-parse-002");
        PARSE003: () = ("RECITE_PARSE003", "diagnostic-parse-003");
        PARSE005: () = ("RECITE_PARSE005", "diagnostic-parse-005");
        PARSE007: () = ("RECITE_PARSE007", "diagnostic-parse-007");
        PARSE008: () = ("RECITE_PARSE008", "diagnostic-parse-008");
        PARSE010: () = ("RECITE_PARSE010", "diagnostic-parse-010");
        PARSE011: () = ("RECITE_PARSE011", "diagnostic-parse-011");
        PARSE012: Reason = ("RECITE_PARSE012", "diagnostic-parse-012");
        PARSE012_UNEXPECTED_CHARACTER: Character =
            ("RECITE_PARSE012", "diagnostic-parse-012-unexpected-character");
        PARSE013: Reason = ("RECITE_PARSE013", "diagnostic-parse-013");
        PARSE013_UNEXPECTED_CHARACTER: Character =
            ("RECITE_PARSE013", "diagnostic-parse-013-unexpected-character");
        PARSE013_NESTING_LIMIT: Limit = ("RECITE_PARSE013", "diagnostic-parse-013-nesting-limit");
        PARSE014: () = ("RECITE_PARSE014", "diagnostic-parse-014");
        PARSE015: () = ("RECITE_PARSE015", "diagnostic-parse-015");
        PARSE016: () = ("RECITE_PARSE016", "diagnostic-parse-016");
        PARSE017: () = ("RECITE_PARSE017", "diagnostic-parse-017");
        PARSE018: () = ("RECITE_PARSE018", "diagnostic-parse-018");
        PARSE019: () = ("RECITE_PARSE019", "diagnostic-parse-019");
        PARSE020: () = ("RECITE_PARSE020", "diagnostic-parse-020");
        PARSE021_WITH_BIND: () = ("RECITE_PARSE021", "diagnostic-parse-021-with-bind");
        PARSE021_ON_CHOICE: () = ("RECITE_PARSE021", "diagnostic-parse-021-on-choice");
        PARSE022: Character = ("RECITE_PARSE022", "diagnostic-parse-022");
        PARSE022_FULL_WIDTH: Character = ("RECITE_PARSE022", "diagnostic-parse-022-full-width");
        PARSE022_NOT_NORMALIZED: Name =
            ("RECITE_PARSE022", "diagnostic-parse-022-not-normalized");
    }
    auxiliary {
        PARSE022_SUGGESTION: Suggestion = "diagnostic-parse-022-help-suggestion";
        PARSE022_NORMALIZED: Suggestion = "diagnostic-parse-022-not-normalized-help-suggestion";
    }
}
