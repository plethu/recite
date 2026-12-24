use super::super::super::raw::RawMetadataDomainDefinition;
use super::super::definitions::{ValueRule, canonical_string_values_at};
use super::super::domains_provenance::{FlatDomainProvenanceInput, lower_flat_domain_provenance};
use super::super::producer::{ProvenanceLocation, validate_origin_keys};
use super::{DomainSite, LoweringContext};
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::availability as availability_contracts;
use crate::schema::FlatMetadataDomain;

pub(super) fn lower(
    context: &mut LoweringContext<'_>,
    site: &DomainSite,
    raw: RawMetadataDomainDefinition,
    allow_duplicate_fingerprints: bool,
) -> Option<FlatMetadataDomain> {
    let Some(values) = raw.values.as_ref() else {
        context
            .diagnostics
            .push(availability_contracts::DOMAIN_VALUES.error(
                format!("metadata domain '{}' requires values", site.name),
                site.span.clone(),
                arguments::Domain {
                    domain: site.name.clone(),
                },
            ));
        return None;
    };
    let values = canonical_string_values_at(
        context,
        &format!("metadata domain '{}'", site.name),
        values,
        &site.path,
        ValueRule::AnyText,
    );
    let provenance = lower_flat_domain_provenance(
        context,
        FlatDomainProvenanceInput {
            origin: raw.origin,
            value_origins: raw.value_origins,
            producer_fingerprints: raw.producer_fingerprints,
            location: ProvenanceLocation {
                owner: &format!("metadata domain '{}'", site.name),
                span: site.span.clone(),
                path: &site.path,
            },
            allow_duplicate_fingerprints,
        },
    );
    let value_origins_path = {
        let mut path = site.path.clone();
        path.push("value_origins".to_owned());
        path
    };
    validate_origin_keys(
        context,
        &format!("metadata domain '{}'", site.name),
        &values,
        provenance.value_origins.keys().cloned(),
        &value_origins_path,
    );
    Some(FlatMetadataDomain { values, provenance })
}
