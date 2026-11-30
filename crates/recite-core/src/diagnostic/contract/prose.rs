use super::arguments::{Detail, TextRuleDetail};

diagnostic_contracts! {
    primary {
        SPELLING: TextRuleDetail = ("RECITE_PROSE001", "diagnostic-prose-001");
        GRAMMAR: TextRuleDetail = ("RECITE_PROSE002", "diagnostic-prose-002");
        STYLE: TextRuleDetail = ("RECITE_PROSE003", "diagnostic-prose-003");
        LANGUAGE: Detail = ("RECITE_PROSE101", "diagnostic-prose-101");
        DICTIONARY: Detail = ("RECITE_PROSE102", "diagnostic-prose-102");
        ENGINE: Detail = ("RECITE_PROSE103", "diagnostic-prose-103");
    }
}
