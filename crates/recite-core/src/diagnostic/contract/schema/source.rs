use super::super::arguments::{Detail, Key, Name};

diagnostic_contracts! {
    primary {
        NATIVE_INVALID: Detail = ("RECITE_SCHEMA001", "diagnostic-schema-001-native-invalid");
        JSON_PARSE: Detail = ("RECITE_SCHEMA001", "diagnostic-schema-001-json-parse");
        TOML_PARSE: Detail = ("RECITE_SCHEMA001", "diagnostic-schema-001-toml-parse");
        TOML_DECODE: Detail = ("RECITE_SCHEMA001", "diagnostic-schema-001-toml-decode");
        NON_FINITE: () = ("RECITE_SCHEMA001", "diagnostic-schema-001-source-non-finite");
        LEGACY_BINDING: () = ("RECITE_SCHEMA001", "diagnostic-schema-001-source-legacy-binding");
        TAGGED_FIELD: Name = ("RECITE_SCHEMA001", "diagnostic-schema-001-source-tagged-field");
        GENERATED_FIELD: Key = ("RECITE_SCHEMA001", "diagnostic-schema-001-source-generated-field");
        PRODUCER_REQUIRED: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-source-producer-required");
        PRODUCER_ID_REQUIRED: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-source-producer-id-required");
        PRODUCER_ID_EMPTY: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-source-producer-id-empty");
        PRODUCER_KIND: () = ("RECITE_SCHEMA001", "diagnostic-schema-001-source-producer-kind");
        READ: Detail = ("RECITE_SCHEMA001", "diagnostic-schema-001-read");
    }
    auxiliary {
        TOML_KEY_NEEDS_QUOTES: () = "diagnostic-schema-001-toml-parse-quotes-help";
    }
}
