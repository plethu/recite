use super::{insert_object, json_literal_string, provenance};
use serde_json::{Map, Value, json};

use crate::schema::{
    AvailabilityReasonArgBinding, ConditionDefinition, MetadataDefinition,
    MetadataDomainDefinition, MissingMetadataContextPolicy, ParameterDefinition, ProjectSchema,
    RegistryDefinition, SchemaLiteralValue, SchemaTypeDefinition,
};

pub(super) fn insert_sections(
    root: &mut serde_json::Map<String, serde_json::Value>,
    schema: &ProjectSchema,
) {
    let mut types = Map::new();
    for (name, definition) in &schema.types {
        match definition {
            SchemaTypeDefinition::Enum(definition) => {
                let mut value = Map::new();
                value.insert("kind".to_owned(), json!("enum"));
                value.insert(
                    "values".to_owned(),
                    json!(definition.values.iter().collect::<Vec<_>>()),
                );
                insert_code_name(&mut value, definition.code_name.as_deref());
                if !definition.value_code_names.is_empty() {
                    let code_names = json!(definition.value_code_names);
                    value.insert("value_code_names".to_owned(), code_names);
                }
                types.insert(name.clone(), Value::Object(value));
            }
        }
    }
    insert_object(root, "types", types);

    let registries = schema
        .registries
        .iter()
        .map(|(name, definition)| (name.clone(), json_registry(definition)))
        .collect();
    insert_object(root, "registries", registries);

    let mut speakers = Map::new();
    for (name, definition) in &schema.speakers {
        let mut value = Map::new();
        if let Some(display_name) = &definition.display_name {
            value.insert("display_name".to_owned(), json!(display_name));
        }
        insert_code_name(&mut value, definition.code_name.as_deref());
        speakers.insert(name.clone(), Value::Object(value));
    }
    insert_object(root, "speakers", speakers);

    // An empty section is left out, so a schema without inputs exports as if it didn't exist.
    if !schema.inputs.is_empty() {
        let inputs = schema
            .inputs
            .iter()
            .map(|(name, input)| (name.clone(), json!({ "type": input.value_type.spelling() })))
            .collect();
        insert_object(root, "inputs", inputs);
    }

    let conditions = schema
        .conditions
        .iter()
        .map(|(name, definition)| (name.clone(), json_condition(definition)))
        .collect();
    insert_object(root, "conditions", conditions);

    let mut reasons = Map::new();
    for (id, reason) in &schema.availability_reasons {
        let mut value = serde_json::Map::new();
        value.insert("template".to_owned(), json!(reason.template));
        value.insert("params".to_owned(), json_params(&reason.params));
        provenance::add_origin(&mut value, reason.origin.as_ref());
        reasons.insert(id.as_str().to_owned(), serde_json::Value::Object(value));
    }
    insert_object(root, "availability_reasons", reasons);

    let mut effects = Map::new();
    for (name, definition) in &schema.effects {
        let modes = definition.modes.iter().map(|mode| mode.as_str());
        let mut value = Map::new();
        value.insert("modes".to_owned(), json!(modes.collect::<Vec<_>>()));
        value.insert("params".to_owned(), json_params(&definition.params));
        insert_code_name(&mut value, definition.code_name.as_deref());
        effects.insert(name.clone(), Value::Object(value));
    }
    insert_object(root, "effects", effects);

    let mut domains = Map::new();
    for (name, definition) in &schema.metadata_domains {
        domains.insert(name.clone(), json_domain(definition));
    }
    insert_object(root, "metadata_domains", domains);

    let metadata = schema
        .metadata
        .iter()
        .map(|(name, definition)| (name.clone(), json_metadata(definition)))
        .collect();
    insert_object(root, "metadata", metadata);

    let mut markup = Map::new();
    for (name, definition) in &schema.markup {
        markup.insert(
            name.clone(),
            json!({
                "requires_closing": definition.requires_closing,
                "translatable": definition.translatable,
                "allows_nesting": definition.allows_nesting
            }),
        );
    }
    insert_object(root, "markup", markup);
}

fn insert_code_name(value: &mut Map<String, Value>, code_name: Option<&str>) {
    if let Some(code_name) = code_name {
        value.insert("code_name".to_owned(), json!(code_name));
    }
}

fn json_registry(definition: &RegistryDefinition) -> Value {
    let mut value = Map::new();
    value.insert(
        "values".to_owned(),
        json!(definition.values.iter().collect::<Vec<_>>()),
    );
    provenance::add_origin(&mut value, definition.origin.as_ref());
    if !definition.value_origins.is_empty() {
        value.insert(
            "value_origins".to_owned(),
            provenance::json_origin_map(&definition.value_origins),
        );
    }
    if !definition.producer_fingerprints.is_empty() {
        value.insert(
            "producer_fingerprints".to_owned(),
            provenance::json_fingerprints(&definition.producer_fingerprints),
        );
    }
    Value::Object(value)
}

fn json_condition(definition: &ConditionDefinition) -> Value {
    let mut value = Map::new();
    value.insert("params".to_owned(), json_params(&definition.params));
    value.insert("returns".to_owned(), json!(definition.returns.to_string()));
    insert_code_name(&mut value, definition.code_name.as_deref());
    if let Some(mapping) = &definition.availability_reason {
        let args = mapping
            .args
            .iter()
            .map(|(name, binding)| (name.clone(), json_binding(binding)))
            .collect::<Map<_, _>>();
        value.insert(
            "availability_reason".to_owned(),
            json!({ "reason": mapping.reason.as_str(), "args": args }),
        );
    }
    Value::Object(value)
}

fn json_metadata(definition: &MetadataDefinition) -> Value {
    let mut value = Map::new();
    value.insert(
        "targets".to_owned(),
        json!(
            definition
                .targets
                .iter()
                .map(|target| target.as_str())
                .collect::<Vec<_>>()
        ),
    );
    value.insert("type".to_owned(), json!(definition.type_ref.to_string()));
    value.insert("repeatable".to_owned(), json!(definition.repeatable));
    if let Some(domain) = &definition.domain {
        value.insert("domain".to_owned(), json!(domain));
    }
    Value::Object(value)
}

fn json_params(params: &[ParameterDefinition]) -> serde_json::Value {
    serde_json::Value::Array(
        params
            .iter()
            .map(|param| {
                let mut value = Map::new();
                value.insert("name".to_owned(), json!(param.name));
                value.insert("type".to_owned(), json!(param.type_ref.to_string()));
                insert_code_name(&mut value, param.code_name.as_deref());
                Value::Object(value)
            })
            .collect(),
    )
}

fn json_binding(binding: &AvailabilityReasonArgBinding) -> serde_json::Value {
    match binding {
        AvailabilityReasonArgBinding::ConditionParam(name) => {
            serde_json::Value::String(format!("${name}"))
        }
        AvailabilityReasonArgBinding::Literal(value) => json_literal(value),
    }
}

fn json_literal(value: &SchemaLiteralValue) -> serde_json::Value {
    match value {
        SchemaLiteralValue::String(value) => serde_json::Value::String(json_literal_string(value)),
        SchemaLiteralValue::Int(value) => serde_json::json!(value),
        SchemaLiteralValue::Float(value) => serde_json::Number::from_str(value).map_or_else(
            |_| serde_json::Value::String(value.clone()),
            serde_json::Value::Number,
        ),
        SchemaLiteralValue::Bool(value) => serde_json::Value::Bool(*value),
    }
}

fn json_domain(domain: &MetadataDomainDefinition) -> serde_json::Value {
    match domain {
        MetadataDomainDefinition::Flat(domain) => {
            let mut value = serde_json::Map::new();
            value.insert("kind".to_owned(), serde_json::json!("flat"));
            value.insert(
                "values".to_owned(),
                serde_json::json!(domain.values.iter().collect::<Vec<_>>()),
            );
            provenance::add_flat_provenance(&mut value, &domain.provenance);
            serde_json::Value::Object(value)
        }
        MetadataDomainDefinition::Contextual(domain) => {
            let mut value = serde_json::Map::new();
            value.insert("kind".to_owned(), serde_json::json!("contextual"));
            value.insert(
                "selector".to_owned(),
                serde_json::json!(domain.selector.to_string()),
            );
            value.insert(
                "values_by_context".to_owned(),
                serde_json::Value::Object(
                    domain
                        .values_by_context
                        .iter()
                        .map(|(name, values)| {
                            (
                                name.clone(),
                                serde_json::json!(values.iter().collect::<Vec<_>>()),
                            )
                        })
                        .collect(),
                ),
            );
            value.insert(
                "missing_context".to_owned(),
                json_missing_context(&domain.missing_context),
            );
            provenance::add_contextual_provenance(&mut value, &domain.provenance);
            serde_json::Value::Object(value)
        }
    }
}

fn json_missing_context(policy: &MissingMetadataContextPolicy) -> serde_json::Value {
    match policy {
        MissingMetadataContextPolicy::Diagnostic => serde_json::json!({ "policy": "diagnostic" }),
        MissingMetadataContextPolicy::Empty => serde_json::json!({ "policy": "empty" }),
        MissingMetadataContextPolicy::Fallback { domain } => {
            serde_json::json!({ "policy": "fallback", "domain": domain })
        }
    }
}

use std::str::FromStr;
