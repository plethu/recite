use super::super::arguments::{
    Actual, ConditionReturnType, EffectMode, Field, FieldCharacter, FieldName, FunctionTypeRef,
    InputTypeRef, KindName, MetadataTarget, MetadataTypeRef, Name, Owner, OwnerDomain, OwnerKey,
    OwnerKindId, OwnerName, OwnerParameter, OwnerParameterTypeRef, OwnerValue, ParameterTypeRef,
    ProjectorInputTypeRef, ProjectorOutputBindingTypeRef, Suggestion, TypeKind, TypeValue, Version,
};

diagnostic_contracts! {
    primary {
        UNSUPPORTED_VERSION: Version =
            ("RECITE_SCHEMA002", "diagnostic-schema-002-unsupported-version");
        SCHEMA_VERSION_TYPE: () = ("RECITE_SCHEMA001", "diagnostic-schema-001-schema-version-type");
        FLOAT_NOT_REPRESENTABLE: Owner =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-float-not-representable");
        PRODUCER_EXPORT_VERSION: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-producer-export-version");
        PRODUCER_FINGERPRINT_EMPTY_ALGORITHM: () = (
            "RECITE_SCHEMA001",
            "diagnostic-schema-001-producer-content-fingerprint-empty-algorithm",
        );
        PRODUCER_FINGERPRINT_BLAKE3_HEX_SHAPE: () = (
            "RECITE_SCHEMA001",
            "diagnostic-schema-001-producer-content-fingerprint-blake3-hex-shape",
        );
        PRODUCER_FINGERPRINT_BLAKE3_HEX_DATA: () = (
            "RECITE_SCHEMA001",
            "diagnostic-schema-001-producer-content-fingerprint-blake3-hex-data",
        );
        PRODUCER_FINGERPRINT_EMPTY_DIGEST: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-producer-content-fingerprint-empty-digest");
        PRODUCER_FINGERPRINT_BLAKE3_DIGEST_LENGTH: Actual = (
            "RECITE_SCHEMA001",
            "diagnostic-schema-001-producer-content-fingerprint-blake3-digest-length",
        );
        ORIGIN_EXTENSION: OwnerKey = ("RECITE_SCHEMA001", "diagnostic-schema-001-origin-extension");
        VALUE_ORIGINS: Owner = ("RECITE_SCHEMA001", "diagnostic-schema-001-value-origins");
        PRODUCER_FINGERPRINT: OwnerKindId =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-producer-fingerprint");
        PROVENANCE_UNKNOWN_VALUE: OwnerKey =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-provenance-unknown-value");
        TYPE_KIND: TypeKind = ("RECITE_SCHEMA001", "diagnostic-schema-001-type-kind");
        VALUE: OwnerValue = ("RECITE_SCHEMA003", "diagnostic-schema-003-value");
        METADATA_TARGET: MetadataTarget =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-metadata-target");
        METADATA_TARGET_DUPLICATE: MetadataTarget =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-metadata-target");
        METADATA_ARRAY_TYPE: MetadataTypeRef =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-metadata-array-type");
        METADATA_DOMAIN_TYPE: MetadataTypeRef =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-metadata-domain-type");
        CONDITION_RETURN: ConditionReturnType =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-condition-return");
        EFFECT_MODE: EffectMode = ("RECITE_SCHEMA001", "diagnostic-schema-001-effect-mode");
        EFFECT_MODE_DUPLICATE: EffectMode =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-effect-mode");
        PARAMETER_DUPLICATE: OwnerParameter =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-parameter");
        PARAMETER_SPECIAL_TYPE: OwnerParameterTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-parameter-special-type");
        INVALID_METADATA_TYPE: MetadataTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-metadata-type");
        INVALID_PARAMETER_TYPE: ParameterTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-parameter-type");
        INVALID_PROJECTION_INPUT_TYPE: ProjectorInputTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-projection-input-type");
        INVALID_PROJECTION_OUTPUT_TYPE: ProjectorOutputBindingTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-projection-output-type");
        INVALID_QUERY_RETURN_TYPE: FunctionTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-query-return-type");
        CONTEXTUAL_DOMAIN_FOR_FLAT: OwnerDomain =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-contextual-domain-for-flat");
        UNKNOWN_METADATA_DOMAIN: OwnerDomain =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-metadata-domain");
        UNKNOWN_ENUM: OwnerName = ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-enum");
        UNKNOWN_REGISTRY: OwnerName =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-registry");
        DUPLICATE_DEFINITION: KindName =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-duplicate-definition");
        EMPTY_VALUE: Field = ("RECITE_SCHEMA001", "diagnostic-schema-001-empty-value");
        INVALID_NAME: Field = ("RECITE_SCHEMA001", "diagnostic-schema-001-invalid-name");
        NAME_CHARACTER: FieldCharacter =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-name-character");
        NAME_FULL_WIDTH: FieldCharacter =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-name-full-width");
        NAME_NOT_NORMALIZED: FieldName =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-name-not-normalized");
        CODE_NAME_UNKNOWN_VALUE: TypeValue =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-code-name-unknown-value");
        INVALID_INPUT_NAME: Name = ("RECITE_SCHEMA001", "diagnostic-schema-001-input-name");
        INVALID_INPUT_TYPE: InputTypeRef =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-invalid-input-type");
    }
    auxiliary {
        NAME_SUGGESTION: Suggestion = "diagnostic-schema-001-name-help-suggestion";
        NAME_NORMALIZED: Suggestion = "diagnostic-schema-001-name-not-normalized-help-suggestion";
    }
}
