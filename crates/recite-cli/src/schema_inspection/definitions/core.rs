use std::collections::BTreeMap;

use recite_core::schema::{
    AvailabilityReasonArgBinding, MetadataDomainDefinition, MissingMetadataContextPolicy,
    SchemaLiteralValue, SchemaTypeDefinition,
};

use super::super::fingerprints::producer_fingerprint_projection;
use super::super::provenance::origin_json;

pub(crate) fn json_type_definition(definition: &SchemaTypeDefinition) -> serde_json::Value {
    match definition {
        SchemaTypeDefinition::Enum(definition) => serde_json::json!({
            "kind": "enum",
            "values": definition.values.iter().collect::<Vec<_>>(),
            "code_name": definition.code_name,
            "value_code_names": definition.value_code_names,
        }),
    }
}

pub(crate) fn json_registry_definition(
    definition: &recite_core::schema::RegistryDefinition,
) -> serde_json::Value {
    serde_json::json!({
        "values": definition.values.iter().collect::<Vec<_>>(),
        "origin": definition.origin.as_ref().map(origin_json),
        "value_origins": definition.value_origins.iter().map(|(name, origin)| (name.clone(), origin_json(origin))).collect::<BTreeMap<_, _>>(),
        "producer_fingerprints": definition.producer_fingerprints.iter().map(producer_fingerprint_projection).collect::<Vec<_>>(),
    })
}

pub(crate) fn json_condition_definition(
    definition: &recite_core::schema::ConditionDefinition,
) -> serde_json::Value {
    serde_json::json!({
        "code_name": definition.code_name,
        "params": definition.params.iter().map(json_call_parameter).collect::<Vec<_>>(),
        "returns": definition.returns.to_string(),
        "availability_reason": definition.availability_reason.as_ref().map(|mapping| serde_json::json!({
            "reason": mapping.reason.as_str(),
            "args": mapping.args.iter().map(|(name, value)| (name.clone(), json_reason_binding(value))).collect::<BTreeMap<_, _>>(),
        })),
    })
}

pub(crate) fn json_availability_reason_definition(
    definition: &recite_core::schema::AvailabilityReasonDefinition,
) -> serde_json::Value {
    serde_json::json!({
        "template": definition.template,
        "params": definition.params.iter().map(json_parameter).collect::<Vec<_>>(),
        "origin": definition.origin.as_ref().map(origin_json),
    })
}

pub(crate) fn json_effect_definition(
    definition: &recite_core::schema::EffectDefinition,
) -> serde_json::Value {
    serde_json::json!({
        "modes": definition.modes.iter().map(|mode| mode.as_str()).collect::<Vec<_>>(),
        "code_name": definition.code_name,
        "params": definition.params.iter().map(json_call_parameter).collect::<Vec<_>>(),
    })
}

pub(crate) fn json_metadata_domain_definition(
    definition: &MetadataDomainDefinition,
) -> serde_json::Value {
    match definition {
        MetadataDomainDefinition::Flat(domain) => serde_json::json!({
            "kind": "flat",
            "values": domain.values.iter().collect::<Vec<_>>(),
            "origin": domain.provenance.origin.as_ref().map(origin_json),
            "value_origins": domain.provenance.value_origins.iter().map(|(name, origin)| (name.clone(), origin_json(origin))).collect::<BTreeMap<_, _>>(),
            "producer_fingerprints": domain.provenance.producer_fingerprints.iter().map(producer_fingerprint_projection).collect::<Vec<_>>(),
        }),
        MetadataDomainDefinition::Contextual(domain) => serde_json::json!({
            "kind": "contextual",
            "selector": domain.selector.to_string(),
            "values_by_context": domain.values_by_context.iter().map(|(name, values)| (name.clone(), values.iter().collect::<Vec<_>>())).collect::<BTreeMap<_, _>>(),
            "missing_context": json_missing_context(&domain.missing_context),
            "origin": domain.provenance.origin.as_ref().map(origin_json),
            "context_origins": domain.provenance.context_origins.iter().map(|(name, origin)| (name.clone(), origin_json(origin))).collect::<BTreeMap<_, _>>(),
            "value_origins": domain.provenance.value_origins.iter().map(|(context, values)| (context.clone(), values.iter().map(|(name, origin)| (name.clone(), origin_json(origin))).collect::<BTreeMap<_, _>>())).collect::<BTreeMap<_, _>>(),
            "producer_fingerprints": domain.provenance.producer_fingerprints.iter().map(producer_fingerprint_projection).collect::<Vec<_>>(),
        }),
    }
}

pub(crate) fn json_missing_context(value: &MissingMetadataContextPolicy) -> serde_json::Value {
    match value {
        MissingMetadataContextPolicy::Diagnostic => serde_json::json!({ "policy": "diagnostic" }),
        MissingMetadataContextPolicy::Empty => serde_json::json!({ "policy": "empty" }),
        MissingMetadataContextPolicy::Fallback { domain } => {
            serde_json::json!({ "policy": "fallback", "domain": domain })
        }
    }
}

pub(crate) fn json_metadata_definition(
    definition: &recite_core::schema::MetadataDefinition,
) -> serde_json::Value {
    serde_json::json!({
        "targets": definition.targets.iter().map(|target| target.as_str()).collect::<Vec<_>>(),
        "type": definition.type_ref.to_string(),
        "repeatable": definition.repeatable,
        "domain": definition.domain,
    })
}

pub(crate) fn json_parameter(
    value: &recite_core::schema::ParameterDefinition,
) -> serde_json::Value {
    serde_json::json!({ "name": value.name, "type": value.type_ref.to_string() })
}

fn json_call_parameter(value: &recite_core::schema::ParameterDefinition) -> serde_json::Value {
    serde_json::json!({
        "name": value.name,
        "type": value.type_ref.to_string(),
        "code_name": value.code_name,
    })
}

pub(crate) fn json_reason_binding(value: &AvailabilityReasonArgBinding) -> serde_json::Value {
    match value {
        AvailabilityReasonArgBinding::ConditionParam(name) => {
            serde_json::json!({ "kind": "condition_param", "name": name })
        }
        AvailabilityReasonArgBinding::Literal(value) => json_literal(value),
    }
}

pub(crate) fn json_literal(value: &SchemaLiteralValue) -> serde_json::Value {
    match value {
        SchemaLiteralValue::String(value) => {
            serde_json::json!({ "kind": "literal", "type": "string", "value": value })
        }
        SchemaLiteralValue::Int(value) => {
            serde_json::json!({ "kind": "literal", "type": "int", "value": value })
        }
        SchemaLiteralValue::Float(value) => {
            serde_json::json!({ "kind": "literal", "type": "float", "value": value })
        }
        SchemaLiteralValue::Bool(value) => {
            serde_json::json!({ "kind": "literal", "type": "bool", "value": value })
        }
    }
}
