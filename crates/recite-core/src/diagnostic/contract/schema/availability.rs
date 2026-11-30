use super::super::arguments::{
    Condition, ConditionArgument, ConditionArgumentExpected, ConditionArgumentExpectedActual,
    ConditionArgumentExpectedConditionParamActual, ConditionArgumentExpectedValue,
    ConditionConditionParam, ConditionReason, Domain, DomainContext, DomainFieldKind, DomainKind,
    DomainPolicy, DomainSelector, Kind, Owner, Reason, ReasonName, ReasonParameter,
    ReasonPlaceholder,
};

diagnostic_contracts! {
    primary {
        NON_BOOL_MAPPING: Condition =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-non-bool-mapping");
        UNKNOWN_REASON: ConditionReason =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-availability-reason");
        TEMPLATE_UNTERMINATED: Reason =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-template-unterminated");
        TEMPLATE_INVALID_NAME: ReasonName =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-template-invalid-name");
        TEMPLATE_UNESCAPED_CLOSING_BRACE: Reason = (
            "RECITE_SCHEMA001",
            "diagnostic-schema-001-availability-template-unescaped-closing-brace",
        );
        TEMPLATE_UNKNOWN_PARAM: ReasonPlaceholder =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-template-unknown-param");
        TEMPLATE_UNUSED_PARAM: ReasonParameter =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-template-unused-param");
        ARGUMENT_DUPLICATE: ConditionArgument =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-availability-argument");
        UNKNOWN_REASON_PARAM: ConditionArgument =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-unknown-reason-param");
        MISSING_REASON_ARG: ConditionArgument =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-missing-reason-arg");
        TAGGED_ONLY_TOML: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-tagged-only-toml");
        TAG_MISSING_KIND: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-tag-missing-kind");
        BINDING_MISSING_NAME: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-binding-missing-name");
        LITERAL_MISSING_VALUE: () =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-literal-missing-value");
        TAG_KIND: Kind = ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-tag-kind");
        BINDING_STRING_TYPE: ConditionArgumentExpected =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-binding-string-type");
        BINDING_INT: ConditionArgument =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-binding-int");
        BINDING_LITERAL_TYPE: ConditionArgumentExpectedActual =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-binding-literal-type");
        BINDING_UNKNOWN_VALUE: ConditionArgumentExpectedValue =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-binding-unknown-value");
        UNKNOWN_CONDITION_PARAM: ConditionConditionParam =
            ("RECITE_SCHEMA004", "diagnostic-schema-004-unknown-condition-param");
        BINDING_TYPE_MISMATCH: ConditionArgumentExpectedConditionParamActual =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-availability-binding-type-mismatch");
        DOMAIN_VALUES: Domain = ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-values");
        DOMAIN_MISSING_CONTEXT: Domain =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-missing-context");
        DOMAIN_SELECTOR_REQUIRED: Domain =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-selector-required");
        DOMAIN_SELECTOR: DomainSelector =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-selector");
        DOMAIN_CONTEXT_VALUES: Domain =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-context-values");
        DOMAIN_CONTEXT_DUPLICATE: DomainContext =
            ("RECITE_SCHEMA003", "diagnostic-schema-003-domain-context");
        DOMAIN_KIND: DomainKind = ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-kind");
        DOMAIN_POLICY_DOMAIN: DomainPolicy =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-policy-domain");
        DOMAIN_FALLBACK_DOMAIN: Domain =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-fallback-domain");
        DOMAIN_POLICY: DomainPolicy = ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-policy");
        DOMAIN_KIND_FIELD: DomainFieldKind =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-domain-kind-field");
        FLAT_VALUE_ORIGINS: Owner =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-flat-value-origins");
        CONTEXT_ORIGIN_NAME: Owner =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-context-origin-name");
        CONTEXTUAL_VALUE_ORIGINS: Owner =
            ("RECITE_SCHEMA001", "diagnostic-schema-001-contextual-value-origins");
        CONTEXT_ORIGINS: Owner = ("RECITE_SCHEMA001", "diagnostic-schema-001-context-origins");
    }
}
