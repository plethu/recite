use super::super::raw::RawMissingMetadataContext;
use super::super::validate::PendingDomainReference;
use super::LoweringContext;
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::availability as availability_contracts;
use crate::schema::MissingMetadataContextPolicy;

pub(super) fn lower_missing_context(
    context: &mut LoweringContext<'_>,
    owner: &str,
    domain_path: &[String],
    raw: Option<RawMissingMetadataContext>,
    pending_domain_refs: &mut Vec<PendingDomainReference>,
) -> MissingMetadataContextPolicy {
    let Some(raw) = raw else {
        return MissingMetadataContextPolicy::Diagnostic;
    };

    let mut policy_path = domain_path.to_vec();
    policy_path.extend(["missing_context".to_owned(), "policy".to_owned()]);
    match raw.policy.as_str() {
        "diagnostic" => {
            if let Some(domain) = raw.domain {
                let mut path = domain_path.to_vec();
                path.extend(["missing_context".to_owned(), "domain".to_owned()]);
                let domain_span = context.value_span_at(&path, &domain);
                context
                    .diagnostics
                    .push(availability_contracts::DOMAIN_POLICY_DOMAIN.error(
                        format!(
                            "metadata domain '{owner}' diagnostic policy must not declare domain"
                        ),
                        domain_span,
                        arguments::DomainPolicy {
                            domain: owner.to_owned(),
                            policy: "diagnostic".to_owned(),
                        },
                    ));
            }
            MissingMetadataContextPolicy::Diagnostic
        }
        "empty" => {
            if let Some(domain) = raw.domain {
                let mut path = domain_path.to_vec();
                path.extend(["missing_context".to_owned(), "domain".to_owned()]);
                let domain_span = context.value_span_at(&path, &domain);
                context
                    .diagnostics
                    .push(availability_contracts::DOMAIN_POLICY_DOMAIN.error(
                        format!("metadata domain '{owner}' empty policy must not declare domain"),
                        domain_span,
                        arguments::DomainPolicy {
                            domain: owner.to_owned(),
                            policy: "empty".to_owned(),
                        },
                    ));
            }
            MissingMetadataContextPolicy::Empty
        }
        "fallback" => {
            let Some(domain) = raw.domain else {
                let span = context.value_span_at(&policy_path, "fallback");
                context
                    .diagnostics
                    .push(availability_contracts::DOMAIN_FALLBACK_DOMAIN.error(
                        format!("metadata domain '{owner}' fallback policy requires domain"),
                        span,
                        arguments::Domain {
                            domain: owner.to_owned(),
                        },
                    ));
                return MissingMetadataContextPolicy::Diagnostic;
            };
            let mut path = domain_path.to_vec();
            path.extend(["missing_context".to_owned(), "domain".to_owned()]);
            let span = context.value_span_at(&path, &domain);
            pending_domain_refs.push(PendingDomainReference {
                owner: format!("metadata domain '{owner}' fallback"),
                domain: domain.clone(),
                require_flat: true,
                span,
            });
            MissingMetadataContextPolicy::Fallback { domain }
        }
        other => {
            let span = context.value_span_at(&policy_path, other);
            context
                .diagnostics
                .push(availability_contracts::DOMAIN_POLICY.error(
                format!(
                    "metadata domain '{owner}' uses unsupported missing_context policy '{other}'"
                ),
                span,
                arguments::DomainPolicy {
                    domain: owner.to_owned(),
                    policy: other.to_owned(),
                },
            ));
            MissingMetadataContextPolicy::Diagnostic
        }
    }
}
