use super::arguments::{
    Context, ContextSourceText, Detail, Escape, Expected, ExpectedActual, Field, Key, Keyword,
    Line, Tag, TagExpectedActual, Value,
};

diagnostic_contracts! {
    primary(explained) {
        // PARSE034 has one presentation for each structural cause. In particular,
        // the no-argument causes do not share a generic default resource: keeping
        // these IDs distinct preserves the useful compatibility message from the PO
        // parser while still allowing callers to supply typed dynamic values for the
        // other causes.
        EXPECTED_DIRECTIVE: () = ("RECITE_PARSE034", "diagnostic-parse-034-expected-directive");
        EXPECTED_QUOTED_STRING: () =
            ("RECITE_PARSE034", "diagnostic-parse-034-expected-quoted-string");
        MISSING_FIELD: Field = ("RECITE_PARSE034", "diagnostic-parse-034-missing-field");
        DUPLICATE_FIELD: Field = ("RECITE_PARSE034", "diagnostic-parse-034-duplicate-field");
        QUOTED_WITHOUT_FIELD: () = ("RECITE_PARSE034", "diagnostic-parse-034-quoted-without-field");
        UNEXPECTED_TRAILING_TEXT: () =
            ("RECITE_PARSE034", "diagnostic-parse-034-unexpected-trailing-text");
        UNTERMINATED_QUOTED_STRING: () =
            ("RECITE_PARSE034", "diagnostic-parse-034-unterminated-quoted-string");
        UNSUPPORTED_ESCAPE: Escape = ("RECITE_PARSE034", "diagnostic-parse-034-unsupported-escape");
        INVALID_FIELD_ORDER: Value =
            ("RECITE_PARSE034", "diagnostic-parse-034-invalid-field-order");
        // ID034 and ID035 retain their default code presentation IDs because their
        // signatures are stable and sufficient for every producer call site.
        INVALID_STABLE_ID: Context = ("RECITE_ID034", "diagnostic-id-034");
        DUPLICATE_KEY: ContextSourceText = ("RECITE_ID035", "diagnostic-id-035");
        PLACEHOLDER_MISMATCH: Detail = ("RECITE_VALIDATE042", "diagnostic-validate-042");
        // InvalidPluralArms has finite causes with different typed arguments. Do not
        // expose the parser's free-form detail as the primary contract: the values
        // are either a known structural sentence, an arm keyword, or numeric counts.
        PLURAL_CONTIGUOUS_ARMS: () =
            ("RECITE_VALIDATE043", "diagnostic-validate-043-contiguous-arms");
        PLURAL_EXPECTED_ARM: Expected =
            ("RECITE_VALIDATE043", "diagnostic-validate-043-expected-arm");
        PLURAL_REQUIRES_SOURCE: () =
            ("RECITE_VALIDATE043", "diagnostic-validate-043-requires-plural-source");
        PLURAL_COUNT: ExpectedActual = ("RECITE_VALIDATE043", "diagnostic-validate-043-count");
        PLURAL_INVALID_ARM: Keyword = ("RECITE_VALIDATE043", "diagnostic-validate-043-invalid-arm");
        // InvalidHeader also has finite structural causes. A header line/key remains
        // a direct string argument; the other cases are deliberately no-argument
        // resources rather than a generic `detail` presentation.
        MULTIPLE_HEADERS: () = ("RECITE_VALIDATE044", "diagnostic-validate-044-multiple-headers");
        HEADER_MISSING_COLON: Line =
            ("RECITE_VALIDATE044", "diagnostic-validate-044-missing-colon");
        HEADER_DUPLICATE_OR_EMPTY: Key =
            ("RECITE_VALIDATE044", "diagnostic-validate-044-duplicate-or-empty");
        INVALID_PLURAL_FORMS: () =
            ("RECITE_VALIDATE044", "diagnostic-validate-044-invalid-plural-forms");
        INVALID_PLURAL_RULE: Detail =
            ("RECITE_VALIDATE044", "diagnostic-validate-044-invalid-plural-rule");
        PLURAL_HEADER_REQUIRED: () =
            ("RECITE_VALIDATE044", "diagnostic-validate-044-plural-header-required");
        MARKUP_ATTRIBUTE: TagExpectedActual = ("RECITE_VALIDATE047", "diagnostic-validate-047");
        MARKUP_NEW_TAG: Tag = ("RECITE_VALIDATE048", "diagnostic-validate-048");
        MARKUP_MISSING_TAG: Tag = ("RECITE_VALIDATE049", "diagnostic-validate-049");
    }
}
