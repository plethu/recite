use super::super::producer::{RawContentFingerprint, RawProducerFingerprint, RawProducerIdentity};
use super::super::validate::validate_non_empty_string;
use super::LoweringContext;
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use crate::schema::{
    ProducerContentFingerprintError, ProducerIdentity, ProducerIdentityError, ProducerIdentityPart,
    ProducerMetadata, producer_content_fingerprint_detailed,
};

pub(super) use super::producer_provenance::{
    ProvenanceLocation, lower_origin, lower_origin_map, lower_origin_value_map,
    lower_producer_fingerprints, origin_entries, validate_origin_keys,
};

pub(super) struct ProducerMetadataInput {
    pub(super) producer: Option<RawProducerIdentity>,
    pub(super) content_fingerprint: Option<RawContentFingerprint>,
    pub(super) schema_export_version: Option<u32>,
    pub(super) inclusion_policy: Option<String>,
    pub(super) producer_fingerprints: Vec<RawProducerFingerprint>,
    pub(super) allow_duplicate_fingerprints: bool,
}

pub(super) fn lower_producer_metadata(
    context: &mut LoweringContext<'_>,
    input: ProducerMetadataInput,
) -> Option<ProducerMetadata> {
    let ProducerMetadataInput {
        producer,
        content_fingerprint,
        schema_export_version,
        inclusion_policy,
        producer_fingerprints,
        allow_duplicate_fingerprints,
    } = input;
    if schema_export_version == Some(0) {
        context
            .diagnostics
            .push(manifest_contracts::PRODUCER_EXPORT_VERSION.error(
                "schema_export_version must be greater than zero",
                context.root_key_span("schema_export_version"),
                (),
            ));
    }
    let producer = producer.and_then(|raw| {
        let kind_valid = validate_non_empty_string(
            context.diagnostics,
            "manifest producer kind",
            &raw.kind,
            context.root_object_value_span("producer", "kind"),
        );
        let id_valid = validate_non_empty_string(
            context.diagnostics,
            "manifest producer id",
            &raw.id,
            context.root_object_value_span("producer", "id"),
        );
        if !(kind_valid && id_valid) {
            return None;
        }
        // The checks above apply the identity's own rule; should the two ever drift apart, the
        // identity's verdict is still reported rather than dropped.
        ProducerIdentity::new(raw.kind, raw.id)
            .map_err(|error| {
                let (ProducerIdentityError::Empty { part }
                | ProducerIdentityError::Whitespace { part }) = error;
                let field = match part {
                    ProducerIdentityPart::Kind => "kind",
                    ProducerIdentityPart::Id => "id",
                };
                context
                    .diagnostics
                    .push(manifest_contracts::EMPTY_VALUE.error(
                        format!("manifest {part} must not be empty"),
                        context.root_object_value_span("producer", field),
                        arguments::Field {
                            field: format!("manifest {part}"),
                        },
                    ));
            })
            .ok()
    });
    let content_fingerprint = content_fingerprint.and_then(|raw| {
        match producer_content_fingerprint_detailed(raw.algorithm, &raw.value) {
            Ok(fingerprint) => Some(fingerprint),
            Err(error) => {
                let message = format!("manifest content_fingerprint is invalid: {error}");
                let span = context.root_key_span("content_fingerprint");
                context.diagnostics.push(match error {
                    ProducerContentFingerprintError::EmptyAlgorithm => {
                        manifest_contracts::PRODUCER_FINGERPRINT_EMPTY_ALGORITHM.error(
                            message,
                            span,
                            (),
                        )
                    }
                    ProducerContentFingerprintError::Blake3HexShape => {
                        manifest_contracts::PRODUCER_FINGERPRINT_BLAKE3_HEX_SHAPE.error(
                            message,
                            span,
                            (),
                        )
                    }
                    ProducerContentFingerprintError::Blake3HexData => {
                        manifest_contracts::PRODUCER_FINGERPRINT_BLAKE3_HEX_DATA.error(
                            message,
                            span,
                            (),
                        )
                    }
                    ProducerContentFingerprintError::EmptyDigest => {
                        manifest_contracts::PRODUCER_FINGERPRINT_EMPTY_DIGEST.error(
                            message,
                            span,
                            (),
                        )
                    }
                    ProducerContentFingerprintError::Blake3DigestLength { actual } => {
                        manifest_contracts::PRODUCER_FINGERPRINT_BLAKE3_DIGEST_LENGTH.error(
                            message,
                            span,
                            arguments::Actual { actual },
                        )
                    }
                });
                None
            }
        }
    });
    if let Some(policy) = &inclusion_policy {
        validate_non_empty_string(
            context.diagnostics,
            "inclusion_policy",
            policy,
            context.root_key_span("inclusion_policy"),
        );
    }

    let fingerprints = lower_producer_fingerprints(
        context,
        producer_fingerprints,
        &[],
        "manifest",
        allow_duplicate_fingerprints,
    );
    if producer.is_none()
        && content_fingerprint.is_none()
        && schema_export_version.is_none()
        && inclusion_policy.is_none()
        && fingerprints.is_empty()
    {
        return None;
    }

    Some(ProducerMetadata {
        producer,
        content_fingerprint,
        schema_export_version,
        inclusion_policy,
        producer_fingerprints: fingerprints,
    })
}
