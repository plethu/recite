use super::super::arguments::{
    Function, Owner, OwnerExpectedActual, OwnerExpectedValue, ProjectorInput,
    ProjectorInputExpectedKeyActual, ProjectorInputName, ProjectorInputNameExpectedActual,
    ProjectorInputOccurrenceKey, ProjectorInputTypeRef, ProjectorKey, ProjectorKeyTarget,
    ProjectorOutput, ProjectorOutputArgument, ProjectorOutputField, ProjectorOutputTarget,
    ProjectorOutputTemplateId, ProjectorOutputTemplateIdArg, ProjectorOutputTemplateIdName,
    ProjectorOutputTemplateIdPlaceholder, ProjectorOwnerExpectedRefActual, ProjectorOwnerRef,
    ProjectorQuery, ProjectorQueryActualFunctionExpected, ProjectorQueryFunction, ProjectorReason,
    Target, TemplateId,
};

diagnostic_contracts! {
    primary {
        CANDIDATE_SOURCE: ProjectorInput =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-candidate-source");
        CANDIDATE_NO_TARGET: ProjectorInput =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-candidate-no-target");
        OCCURRENCE_REPEAT: ProjectorInputOccurrenceKey =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-occurrence-repeat");
        OCCURRENCE_ALL_TYPE: ProjectorInputTypeRef =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-occurrence-all-type");
        CANDIDATE_TYPE_MISMATCH: ProjectorInputExpectedKeyActual =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-candidate-type-mismatch");
        OCCURRENCE_ARRAY: ProjectorInputTypeRef =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-occurrence-array");
        REASON_NO_SELECTOR: ProjectorInput =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-reason-no-selector");
        REASON_ARG: ProjectorInputName =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-projection-reason-arg");
        REASON_TYPE: ProjectorInputNameExpectedActual =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-reason-type");
        OCCURRENCE: ProjectorInputName =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-occurrence");
        FIELD_DUPLICATE: ProjectorOutputField =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-projection-field");
        INPUT_DUPLICATE: ProjectorInput =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-projection-input");
        LABEL_TEMPLATE_DUPLICATE: TemplateId =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-label-template");
        LABEL_ARGUMENT_DUPLICATE: ProjectorOutputArgument =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-label-argument");
        LABEL_UNTERMINATED: ProjectorOutputTemplateId =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-label-placeholder-unterminated");
        LABEL_INVALID_NAME: ProjectorOutputTemplateIdName =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-label-placeholder-invalid-name");
        LABEL_UNESCAPED_CLOSING_BRACE: ProjectorOutputTemplateId =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-label-placeholder-unescaped-closing-brace");
        LABEL_UNKNOWN_ARG: ProjectorOutputTemplateIdPlaceholder =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-label-unknown-arg");
        LABEL_UNUSED_ARG: ProjectorOutputTemplateIdArg =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-label-unused-arg");
        LITERAL_INT: Owner = ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-literal-int");
        LITERAL_TYPE: OwnerExpectedActual =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-literal-type");
        LITERAL_UNKNOWN: OwnerExpectedValue =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-literal-unknown");
        OUTPUT_DUPLICATE: ProjectorOutput =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-projection-output");
        OUTPUT_TARGET: ProjectorOutputTarget =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-output-target");
        QUERY_MAX_CALLS: Function = ("RECITE_SCHEMA001", "diagnostic-schema-001-query-max-calls");
        QUERY_DUPLICATE: ProjectorQuery =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-projection-query");
        UNKNOWN_QUERY_FUNCTION: ProjectorQueryFunction =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-query-function");
        QUERY_ARG_COUNT: ProjectorQueryActualFunctionExpected =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-query-arg-count");
        UNKNOWN_REF: ProjectorOwnerRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-projection-ref");
        REF_TYPE: ProjectorOwnerExpectedRefActual =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-ref-type");
        REQUIRED_METADATA_DUPLICATE: ProjectorKey =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-required-metadata");
        UNKNOWN_REASON_SELECTOR: ProjectorReason =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-projection-reason");
        SELECTOR_TARGET: Target =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-selector-target");
        UNKNOWN_METADATA_KEY: ProjectorKey =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-metadata-key");
        METADATA_TARGET: ProjectorKeyTarget =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-projection-metadata-target");
    }
}
