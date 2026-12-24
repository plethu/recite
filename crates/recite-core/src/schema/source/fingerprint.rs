use crate::compiled::ContentFingerprint;
use crate::schema::{
    ParameterDefinition, ProducerFingerprint, ProjectSchema, SchemaTypeDefinition,
};

/// Compute the source-owned fingerprint: canonical semantic content, code
/// names and the stable producer identity. Formatting, comments, and map insertion order do
/// not affect it; semantic arrays are retained by the canonical model.
#[expect(
    clippy::expect_used,
    reason = "this helper owns the BLAKE3 digest-to-fingerprint invariant"
)]
pub(crate) fn source_fingerprint(schema: &ProjectSchema) -> ContentFingerprint {
    let mut bytes = Vec::from(b"recite-schema-source-fingerprint-v1\0".as_slice());
    if let Some(metadata) = &schema.producer_metadata
        && let Some(producer) = &metadata.producer
    {
        bytes.extend_from_slice(producer.kind().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(producer.id().as_bytes());
    }
    bytes.push(0);
    bytes.extend_from_slice(schema.canonical_content_fingerprint().digest().as_bytes());
    for part in code_names(schema).into_iter().flatten() {
        bytes.extend_from_slice(&(part.len() as u64).to_le_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    ContentFingerprint::blake3(blake3::hash(&bytes).as_bytes().to_vec())
        .expect("BLAKE3 always produces a valid content fingerprint")
}

/// Where each `code_name` is, and the name. The canonical content leaves them out because compiled
/// dialogue doesn't depend on them, but code generated from an exported manifest does.
fn code_names(schema: &ProjectSchema) -> Vec<[&str; 4]> {
    let mut names = Vec::new();
    for (name, SchemaTypeDefinition::Enum(definition)) in &schema.types {
        names.extend(entry_code_name(
            "types",
            name,
            definition.code_name.as_deref(),
        ));
        for (value, code_name) in &definition.value_code_names {
            names.push(["types", name, value, code_name]);
        }
    }
    for (name, definition) in &schema.speakers {
        names.extend(entry_code_name(
            "speakers",
            name,
            definition.code_name.as_deref(),
        ));
    }
    for (name, definition) in &schema.conditions {
        names.extend(entry_code_name(
            "conditions",
            name,
            definition.code_name.as_deref(),
        ));
        names.extend(parameter_code_names("conditions", name, &definition.params));
    }
    for (name, definition) in &schema.effects {
        names.extend(entry_code_name(
            "effects",
            name,
            definition.code_name.as_deref(),
        ));
        names.extend(parameter_code_names("effects", name, &definition.params));
    }
    names
}

fn entry_code_name<'schema>(
    section: &'schema str,
    name: &'schema str,
    code_name: Option<&'schema str>,
) -> Option<[&'schema str; 4]> {
    code_name.map(|code_name| [section, name, "", code_name])
}

fn parameter_code_names<'schema>(
    section: &'schema str,
    name: &'schema str,
    params: &'schema [ParameterDefinition],
) -> impl Iterator<Item = [&'schema str; 4]> {
    params.iter().filter_map(move |param| {
        let code_name = param.code_name.as_deref()?;
        Some([section, name, param.name.as_str(), code_name])
    })
}

pub(crate) fn source_producer_fingerprint(
    schema: &ProjectSchema,
    source_fingerprint: &ContentFingerprint,
) -> Option<ProducerFingerprint> {
    let producer = schema.producer_metadata.as_ref()?.producer.as_ref()?;
    Some(ProducerFingerprint {
        id: producer.id().to_owned(),
        kind: producer.kind().to_owned(),
        algorithm: source_fingerprint.algorithm().as_str().to_owned(),
        value: hex::encode(source_fingerprint.digest().as_bytes()),
    })
}
